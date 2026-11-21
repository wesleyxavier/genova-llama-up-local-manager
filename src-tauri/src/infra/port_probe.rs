use crate::domain::config::{ApiError, ApiErrorCode};
use std::net::TcpListener;

pub trait PortChecker: Send + Sync {
    fn ensure_port_free(&self, host: &str, port: u16) -> Result<(), ApiError>;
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
}
