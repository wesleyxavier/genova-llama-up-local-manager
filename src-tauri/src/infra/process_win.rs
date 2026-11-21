use crate::domain::config::{ApiError, ApiErrorCode};
use std::os::windows::io::AsRawHandle;
use std::process::Stdio;
use tokio::process::{Child, Command};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Owns a Windows Job Object handle WITHOUT `KILL_ON_JOB_CLOSE`.
/// Explicit `terminate_tree()` calls `TerminateJobObject` to kill the spawned process
/// and all its descendants cleanly on Stop/Exit, while leaving processes alive on
/// manager crash so FR-031 crash recovery can detect and reattach/terminate them.
pub struct WinJobHandle(HANDLE);

// Safety: Windows Job Object handles are kernel handles safe to send/share across threads.
unsafe impl Send for WinJobHandle {}
unsafe impl Sync for WinJobHandle {}

impl WinJobHandle {
    pub fn terminate_tree(&self) -> Result<(), ApiError> {
        // Safety: self.0 is a valid Job Object handle owned by this struct.
        let ok = unsafe { TerminateJobObject(self.0, 1) };
        if ok == 0 {
            let err = std::io::Error::last_os_error();
            return Err(ApiError::new(
                ApiErrorCode::ProcessSpawnFailed,
                format!("Falha ao encerrar árvore de processos (TerminateJobObject): {err}"),
            ));
        }
        Ok(())
    }
}

impl Drop for WinJobHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // Safety: closes our handle only; no KILL_ON_JOB_CLOSE limit was set.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

pub struct SpawnedProcess {
    pub child: Child,
    pub pid: u32,
    pub creation_time: u64,
    pub job: WinJobHandle,
}

pub fn spawn_llama_process(executable: &str, args: &[String]) -> Result<SpawnedProcess, ApiError> {
    let mut cmd = Command::new(executable);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

    let child = cmd.spawn().map_err(|e| {
        ApiError::new(
            ApiErrorCode::ProcessSpawnFailed,
            format!("Não foi possível iniciar '{executable}': {e}"),
        )
    })?;

    let pid = child.id().ok_or_else(|| {
        ApiError::new(
            ApiErrorCode::ProcessSpawnFailed,
            "Processo iniciado sem PID atribuído.",
        )
    })?;

    // Safety: CreateJobObjectW(null, null) creates an unnamed job object.
    let job_handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if job_handle.is_null() {
        let err = std::io::Error::last_os_error();
        return Err(ApiError::new(
            ApiErrorCode::ProcessSpawnFailed,
            format!("Falha ao criar Windows Job Object: {err}"),
        ));
    }
    let job = WinJobHandle(job_handle);

    if let Some(proc_raw) = child.raw_handle() {
        // Safety: proc_raw is a valid process handle from tokio::process::Child.
        let assigned = unsafe { AssignProcessToJobObject(job.0, proc_raw as HANDLE) };
        if assigned == 0 {
            let err = std::io::Error::last_os_error();
            tracing::warn!(pid, "AssignProcessToJobObject retornou erro: {err}");
        }
    } else if let Some(std_handle) = open_process_query(pid) {
        let _ = unsafe { AssignProcessToJobObject(job.0, std_handle) };
        unsafe { CloseHandle(std_handle) };
    }

    let creation_time = query_process_creation_time(pid).unwrap_or(0);

    Ok(SpawnedProcess {
        child,
        pid,
        creation_time,
        job,
    })
}

fn open_process_query(pid: u32) -> Option<HANDLE> {
    // Safety: standard Win32 OpenProcess with query permissions.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        None
    } else {
        Some(handle)
    }
}

pub fn query_process_creation_time(pid: u32) -> Option<u64> {
    let handle = open_process_query(pid)?;
    let mut creation = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut exit = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut kernel = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut user = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };

    // Safety: all pointers point to valid stack FILETIME structs.
    let ok = unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) };
    unsafe { CloseHandle(handle) };

    if ok == 0 {
        return None;
    }

    // If exit time is non-zero and process already exited, verify via sysinfo/exit or return creation.
    let c64 = ((creation.dwHighDateTime as u64) << 32) | (creation.dwLowDateTime as u64);
    Some(c64)
}

pub fn is_process_alive_with_creation_time(pid: u32, expected_creation_time: u64) -> bool {
    let mut sys = sysinfo::System::new();
    let sys_pid = sysinfo::Pid::from_u32(pid);
    sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[sys_pid]), true);
    if sys.process(sys_pid).is_none() {
        return false;
    }
    if expected_creation_time == 0 {
        return true;
    }
    query_process_creation_time(pid)
        .map(|actual| actual == expected_creation_time)
        .unwrap_or(false)
}

pub fn terminate_pid_force(pid: u32) -> Result<(), ApiError> {
    // Safety: opens target process with PROCESS_TERMINATE to kill orphan process.
    let handle = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
    if handle.is_null() {
        let err = std::io::Error::last_os_error();
        return Err(ApiError::new(
            ApiErrorCode::ProcessSpawnFailed,
            format!("Não foi possível abrir o processo {pid} para encerramento: {err}"),
        ));
    }
    let ok = unsafe { TerminateProcess(handle, 1) };
    unsafe { CloseHandle(handle) };
    if ok == 0 {
        let err = std::io::Error::last_os_error();
        return Err(ApiError::new(
            ApiErrorCode::ProcessSpawnFailed,
            format!("Falha ao encerrar processo {pid}: {err}"),
        ));
    }
    Ok(())
}

#[allow(dead_code)]
fn _ensure_as_raw_handle_imported<T: AsRawHandle>(_t: &T) {}
