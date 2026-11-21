use std::env;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

fn out(msg: &str) {
    let _ = writeln!(std::io::stdout(), "{msg}");
}

fn err_out(msg: &str) {
    let _ = writeln!(std::io::stderr(), "{msg}");
}

fn parse_arg(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mode = parse_arg(&args, "--fake-mode")
        .or_else(|| env::var("FAKE_LLAMA_MODE").ok())
        .unwrap_or_else(|| "normal".to_string());
    let marker_arg =
        parse_arg(&args, "--fake-marker").or_else(|| env::var("FAKE_LLAMA_MARKER").ok());
    let port: u16 = parse_arg(&args, "--port")
        .and_then(|s| s.parse().ok())
        .unwrap_or(8080);
    let host = parse_arg(&args, "--host").unwrap_or_else(|| "127.0.0.1".to_string());
    let ctx: u32 = parse_arg(&args, "-c")
        .and_then(|s| s.parse().ok())
        .unwrap_or(4096);

    out(&format!(
        "[INFO] fake_llama_server starting on {host}:{port} mode={mode} n_ctx={ctx}"
    ));

    if mode == "always_fail" {
        err_out("[ERROR] llama_model_load: error loading model: invalid magic");
        std::process::exit(1);
    }

    if mode == "crash_once_then_ok" {
        if let Some(marker) = marker_arg.as_deref() {
            let path = std::path::Path::new(marker);
            if !path.exists() {
                let _ = std::fs::write(path, "crashed");
                err_out("[ERROR] simulated startup crash before ready");
                std::process::exit(42);
            }
        }
    }

    let listener = match TcpListener::bind((host.as_str(), port)) {
        Ok(l) => l,
        Err(e) => {
            err_out(&format!(
                "[ERROR] failed to bind HTTP server socket: address already in use ({e})"
            ));
            std::process::exit(2);
        }
    };

    let loading_forever = mode == "slow_loading";
    let ready = Arc::new(AtomicBool::new(false));
    let ready_bg = Arc::clone(&ready);

    if !loading_forever {
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(80));
            ready_bg.store(true, Ordering::SeqCst);
            out(&format!(
                "[INFO] HTTP server listening on http://127.0.0.1:{port} (max n_ctx = {ctx})"
            ));
        });
    }

    if mode == "crash_after_ready" {
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(350));
            err_out("[ERROR] simulated unexpected process crash");
            std::process::exit(7);
        });
    }

    if mode == "emit_context_error_after_ready" {
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(250));
            err_out(&format!(
                "[ERROR] slot 0: request (9500 tokens) exceeds the available context size ({ctx} tokens)"
            ));
        });
    }

    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            continue;
        };
        let mut buf = [0u8; 2048];
        let n = stream.read(&mut buf).unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]);
        let first_line = req.lines().next().unwrap_or("");

        let (status, content_type, body) = if first_line.starts_with("GET /health") {
            if ready.load(Ordering::SeqCst) {
                (
                    "200 OK",
                    "application/json",
                    r#"{"status":"ok"}"#.to_string(),
                )
            } else {
                (
                    "503 Service Unavailable",
                    "application/json",
                    r#"{"status":"loading model"}"#.to_string(),
                )
            }
        } else if first_line.starts_with("GET /metrics") {
            let body = "llamacpp:predicted_tokens_seconds 48.2\nllamacpp:prompt_tokens_seconds 650.0\nllamacpp:kv_cache_usage_ratio 0.25\nllamacpp:requests_processing 1\n".to_string();
            ("200 OK", "text/plain", body)
        } else if first_line.starts_with("GET /slots") {
            (
                "200 OK",
                "application/json",
                r#"[{"id":0,"is_processing":true,"state":1},{"id":1,"is_processing":false,"state":0}]"#.to_string(),
            )
        } else if first_line.starts_with("POST /slots/") && first_line.contains("action=erase") {
            out("[DEBUG] [kv_cache] slot 0 freed: evicted 1745 cached tokens");
            (
                "200 OK",
                "application/json",
                r#"{"id_slot":0,"n_erased":1745}"#.to_string(),
            )
        } else if first_line.starts_with("POST /trigger-context-error") {
            err_out(&format!(
                "[ERROR] llama_tokenize_with_context: prompt length 8420 exceeds configured n_ctx ({ctx}). Slot 0 aborted."
            ));
            (
                "400 Bad Request",
                "application/json",
                r#"{"error":"context exceeded"}"#.to_string(),
            )
        } else {
            (
                "404 Not Found",
                "application/json",
                r#"{"error":"not found"}"#.to_string(),
            )
        };

        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(response.as_bytes());
    }
}
