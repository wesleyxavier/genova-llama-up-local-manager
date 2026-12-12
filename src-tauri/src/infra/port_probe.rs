use crate::domain::config::{ApiError, ApiErrorCode};
use serde::{Deserialize, Serialize};
use std::net::TcpListener;
use std::path::Path;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, HANDLE, NO_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID, MIB_TCPROW_OWNER_PID,
    MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PortOwnerInfo {
    pub port: u16,
    pub pid: u32,
    pub process_name: String,
    pub is_managed: bool,
}

pub trait PortChecker: Send + Sync {
    fn ensure_port_free(&self, host: &str, port: u16) -> Result<(), ApiError>;
}

pub trait PortOwnerProbe: Send + Sync {
    fn inspect_port_owner(&self, port: u16) -> Option<PortOwnerInfo>;
}

pub struct TcpPortChecker;

impl PortChecker for TcpPortChecker {
    fn ensure_port_free(&self, host: &str, port: u16) -> Result<(), ApiError> {
        let bind_host = if host.trim().is_empty() {
            "127.0.0.1"
        } else {
            host.trim()
        };

        // Always verify loopback first, and also the explicit interface if different.
        if TcpListener::bind(("127.0.0.1", port)).is_err() {
            return Err(ApiError {
                code: ApiErrorCode::PortInUse,
                field: Some("port".into()),
                message: format!("A porta {port} já está em uso no sistema por outro processo."),
                details: None,
            });
        }

        if bind_host != "127.0.0.1" && bind_host != "localhost" {
            if let Err(e) = TcpListener::bind((bind_host, port)) {
                return Err(ApiError {
                    code: ApiErrorCode::PortInUse,
                    field: Some("port".into()),
                    message: format!("Não foi possível reservar {bind_host}:{port}: {e}"),
                    details: None,
                });
            }
        }

        Ok(())
    }
}

pub struct WindowsPortOwnerProbe;

impl PortOwnerProbe for WindowsPortOwnerProbe {
    fn inspect_port_owner(&self, port: u16) -> Option<PortOwnerInfo> {
        let pid = find_listener_pid_v4(port).or_else(|| find_listener_pid_v6(port))?;
        let process_name = query_process_name(pid).unwrap_or_else(|| format!("PID {pid}"));
        Some(PortOwnerInfo {
            port,
            pid,
            process_name,
            is_managed: false,
        })
    }
}

fn fetch_tcp_table(address_family: u32) -> Option<Vec<u8>> {
    let mut size: u32 = 0;
    // Safety: probing required buffer size with null pointer is documented by Win32 API.
    let status = unsafe {
        GetExtendedTcpTable(
            std::ptr::null_mut(),
            &mut size,
            0,
            address_family,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if status != ERROR_INSUFFICIENT_BUFFER || size == 0 {
        return None;
    }

    let mut buffer = vec![0u8; size as usize];
    // Retry once if the table grew between size probe and actual read.
    for _ in 0..2 {
        let mut buf_size = buffer.len() as u32;
        // Safety: buffer has `buf_size` writable bytes and is aligned sufficiently when read via read_unaligned.
        let status = unsafe {
            GetExtendedTcpTable(
                buffer.as_mut_ptr().cast(),
                &mut buf_size,
                0,
                address_family,
                TCP_TABLE_OWNER_PID_LISTENER,
                0,
            )
        };
        if status == NO_ERROR {
            buffer.truncate(buf_size as usize);
            return Some(buffer);
        }
        if status == ERROR_INSUFFICIENT_BUFFER && buf_size > buffer.len() as u32 {
            buffer.resize(buf_size as usize, 0);
            continue;
        }
        return None;
    }
    None
}

fn scan_tcp_table<Row>(
    address_family: u32,
    rows_offset: usize,
    port: u16,
    extract: impl Fn(&Row) -> (u32, u32),
) -> Option<u32> {
    let buffer = fetch_tcp_table(address_family)?;
    if buffer.len() < std::mem::size_of::<u32>() {
        return None;
    }

    // Safety: Win32 MIB_TCP*TABLE_OWNER_PID begins with `dwNumEntries: u32`.
    let num_entries = unsafe { std::ptr::read_unaligned(buffer.as_ptr().cast::<u32>()) } as usize;
    let row_size = std::mem::size_of::<Row>();

    for i in 0..num_entries {
        let offset = rows_offset + i * row_size;
        if offset + row_size > buffer.len() {
            break;
        }
        // Safety: `offset..offset + row_size` is verified within `buffer` bounds.
        let row = unsafe { std::ptr::read_unaligned(buffer.as_ptr().add(offset).cast::<Row>()) };
        let (raw_port, pid) = extract(&row);
        if u16::from_be(raw_port as u16) == port {
            return Some(pid);
        }
    }

    None
}

fn find_listener_pid_v4(port: u16) -> Option<u32> {
    scan_tcp_table::<MIB_TCPROW_OWNER_PID>(
        AF_INET as u32,
        std::mem::offset_of!(MIB_TCPTABLE_OWNER_PID, table),
        port,
        |row| (row.dwLocalPort, row.dwOwningPid),
    )
}

fn find_listener_pid_v6(port: u16) -> Option<u32> {
    scan_tcp_table::<MIB_TCP6ROW_OWNER_PID>(
        AF_INET6 as u32,
        std::mem::offset_of!(MIB_TCP6TABLE_OWNER_PID, table),
        port,
        |row| (row.dwLocalPort, row.dwOwningPid),
    )
}

struct HandleGuard(HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // Safety: `self.0` is a valid Win32 handle opened by this module.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

fn query_process_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }

    // Safety: standard Win32 OpenProcess with limited query access.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let _guard = HandleGuard(handle);

    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32;
    // Safety: `buf` has `len` u16 elements and `handle` is valid.
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
    if ok == 0 || len == 0 {
        return None;
    }

    let full_path = String::from_utf16_lossy(&buf[..len as usize]);
    Path::new(&full_path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .or(Some(full_path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tcp_port_checker_detects_bound_port_and_allows_free_port() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let occupied_port = listener.local_addr().unwrap().port();

        let checker = TcpPortChecker;
        let err = checker
            .ensure_port_free("127.0.0.1", occupied_port)
            .unwrap_err();
        assert_eq!(err.code, ApiErrorCode::PortInUse);

        drop(listener);
        assert!(checker.ensure_port_free("127.0.0.1", occupied_port).is_ok());
    }

    #[test]
    fn windows_port_owner_probe_detects_current_process_listener_and_none_when_dropped() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();

        let probe = WindowsPortOwnerProbe;
        let info = probe
            .inspect_port_owner(port)
            .expect("expected WindowsPortOwnerProbe to find bound listener");

        assert_eq!(info.port, port);
        assert_eq!(info.pid, std::process::id());
        assert!(!info.process_name.is_empty());
        assert!(!info.is_managed);

        drop(listener);
        assert!(probe.inspect_port_owner(port).is_none());
    }

    #[test]
    fn windows_port_owner_probe_detects_ipv6_listener() {
        let Ok(listener) = TcpListener::bind(("::1", 0)) else {
            return;
        };
        let port = listener.local_addr().unwrap().port();

        let probe = WindowsPortOwnerProbe;
        let info = probe
            .inspect_port_owner(port)
            .expect("expected WindowsPortOwnerProbe to find IPv6 bound listener");

        assert_eq!(info.port, port);
        assert_eq!(info.pid, std::process::id());
        assert!(!info.is_managed);
    }

    #[test]
    fn query_process_name_handles_zero_and_current_pid() {
        assert!(query_process_name(0).is_none());
        let name = query_process_name(std::process::id()).expect("current process name");
        assert!(name.to_ascii_lowercase().ends_with(".exe"));
    }
}
