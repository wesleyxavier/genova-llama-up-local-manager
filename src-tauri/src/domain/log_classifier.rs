use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShellStream {
    Stdout,
    Stderr,
    System,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Info,
    Warn,
    Error,
    Debug,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCategory {
    ContextLimitExceeded,
    OutOfMemory,
    ModelLoadFailed,
    PortInUse,
    ProcessExited,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShellLine {
    pub seq: u64,
    pub profile_id: String,
    pub timestamp_utc: String,
    pub stream: ShellStream,
    pub level: LogLevel,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_category: Option<ErrorCategory>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    ContextLimitExceeded,
    RestartExhausted,
    VramBlocked,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppAlert {
    pub id: String,
    pub kind: AlertKind,
    pub profile_id: String,
    pub profile_name: String,
    pub port: u16,
    pub timestamp_utc: String,
    pub title: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guidance: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_context_size: Option<u32>,
    pub acknowledged: bool,
}

pub fn classify_line(
    profile_id: &str,
    profile_name: &str,
    port: u16,
    current_context_size: u32,
    stream: ShellStream,
    text: impl Into<String>,
    seq: u64,
) -> (ShellLine, Option<AppAlert>) {
    let raw = text.into();
    let lower = raw.to_ascii_lowercase();
    let now = Utc::now().to_rfc3339();

    let error_category = detect_error_category(&lower);
    let level = infer_level(&raw, &lower, stream, error_category);

    let line = ShellLine {
        seq,
        profile_id: profile_id.to_string(),
        timestamp_utc: now.clone(),
        stream,
        level,
        text: raw.clone(),
        error_category,
    };

    let alert = match error_category {
        Some(ErrorCategory::ContextLimitExceeded) => {
            let suggested = current_context_size.saturating_mul(2).max(8192);
            Some(AppAlert {
                id: Uuid::new_v4().to_string(),
                kind: AlertKind::ContextLimitExceeded,
                profile_id: profile_id.to_string(),
                profile_name: profile_name.to_string(),
                port,
                timestamp_utc: now,
                title: "Limite de contexto ultrapassado".to_string(),
                message: format!(
                    "A instância '{profile_name}' (porta {port}) recebeu um prompt maior que o limite atual (-c {current_context_size}). Detalhe: {raw}"
                ),
                guidance: Some(format!(
                    "Aumente o tamanho de contexto (-c / --ctx-size) no perfil para {suggested} e reinicie, ou limpe o KV cache do slot."
                )),
                suggested_context_size: Some(suggested),
                acknowledged: false,
            })
        }
        Some(ErrorCategory::OutOfMemory) => Some(AppAlert {
            id: Uuid::new_v4().to_string(),
            kind: AlertKind::Error,
            profile_id: profile_id.to_string(),
            profile_name: profile_name.to_string(),
            port,
            timestamp_utc: now,
            title: "Memória / VRAM insuficiente".to_string(),
            message: format!("'{profile_name}' (porta {port}) falhou por falta de memória: {raw}"),
            guidance: Some(
                "Encerre outra instância GPU, reduza -c ou utilize um perfil no modo Somente CPU."
                    .to_string(),
            ),
            suggested_context_size: None,
            acknowledged: false,
        }),
        Some(ErrorCategory::ModelLoadFailed) => Some(AppAlert {
            id: Uuid::new_v4().to_string(),
            kind: AlertKind::Error,
            profile_id: profile_id.to_string(),
            profile_name: profile_name.to_string(),
            port,
            timestamp_utc: now,
            title: "Falha ao carregar modelo".to_string(),
            message: format!("'{profile_name}' (porta {port}) não conseguiu carregar o modelo: {raw}"),
            guidance: Some("Verifique se o arquivo .gguf está íntegro e compatível com esta versão do llama-server.".to_string()),
            suggested_context_size: None,
            acknowledged: false,
        }),
        Some(ErrorCategory::PortInUse) => Some(AppAlert {
            id: Uuid::new_v4().to_string(),
            kind: AlertKind::Error,
            profile_id: profile_id.to_string(),
            profile_name: profile_name.to_string(),
            port,
            timestamp_utc: now,
            title: "Porta em uso".to_string(),
            message: format!("'{profile_name}' não conseguiu vincular a porta {port}: {raw}"),
            guidance: Some("Escolha outra porta disponível no perfil.".to_string()),
            suggested_context_size: None,
            acknowledged: false,
        }),
        Some(ErrorCategory::ProcessExited) | None => None,
    };

    (line, alert)
}

fn detect_error_category(lower: &str) -> Option<ErrorCategory> {
    // Priority 1: Context limit exceeded
    if lower.contains("exceeds the available context size")
        || lower.contains("context size has been exceeded")
        || lower.contains("exceeds max configured context window")
        || lower.contains("prompt is too long")
        || lower.contains("context_limit_exceeded")
        || (lower.contains("n_ctx")
            && (lower.contains("exceed")
                || lower.contains("aborted")
                || lower.contains("error")
                || lower.contains("too large")))
    {
        return Some(ErrorCategory::ContextLimitExceeded);
    }

    // Priority 2: Out of memory / VRAM
    if lower.contains("out of memory")
        || lower.contains("cudamalloc failed")
        || lower.contains("failed to allocate")
        || lower.contains("insufficient memory")
        || lower.contains("vram allocation")
    {
        return Some(ErrorCategory::OutOfMemory);
    }

    // Priority 3: Model load failed
    if lower.contains("failed to load model")
        || lower.contains("error loading model")
        || lower.contains("invalid magic")
        || lower.contains("unknown model architecture")
        || lower.contains("failed to open gguf")
    {
        return Some(ErrorCategory::ModelLoadFailed);
    }

    // Priority 4: Port in use
    if lower.contains("failed to bind")
        || lower.contains("address already in use")
        || lower.contains("couldn't bind")
    {
        return Some(ErrorCategory::PortInUse);
    }

    None
}

fn has_prefix_token(trimmed: &str, token: &str) -> bool {
    trimmed
        .strip_prefix(token)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

fn infer_level(
    raw: &str,
    lower: &str,
    stream: ShellStream,
    category: Option<ErrorCategory>,
) -> LogLevel {
    let trimmed = raw.trim_start();
    let trimmed_lower = lower.trim_start();

    if has_prefix_token(trimmed, "W")
        || has_prefix_token(trimmed_lower, "warn")
        || trimmed_lower.starts_with("warn:")
        || trimmed_lower.starts_with("[warn]")
        || has_prefix_token(trimmed_lower, "warning")
        || trimmed_lower.starts_with("warning:")
    {
        return LogLevel::Warn;
    }

    if category.is_some()
        || has_prefix_token(trimmed, "E")
        || has_prefix_token(trimmed_lower, "error")
        || trimmed_lower.starts_with("error:")
        || trimmed_lower.starts_with("[error]")
    {
        return LogLevel::Error;
    }

    if has_prefix_token(trimmed, "D")
        || has_prefix_token(trimmed_lower, "debug")
        || trimmed_lower.starts_with("debug:")
        || lower.contains("[debug]")
        || lower.contains("[kv_cache]")
    {
        return LogLevel::Debug;
    }

    if lower.contains("[warn]")
        || lower.contains("warning")
        || lower.contains("control-looking token")
    {
        return LogLevel::Warn;
    }

    if lower.contains("[error]")
        || lower.contains("error:")
        || lower.contains(" error ")
        || lower.ends_with(" error")
        || lower.contains("fatal")
        || lower.contains("exception")
        || lower.contains("panic")
        || lower.contains("failed")
        || (stream == ShellStream::Stderr && (lower.contains("err:") || lower.contains("[err]")))
    {
        return LogLevel::Error;
    }

    LogLevel::Info
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_limit_exceeded_has_highest_priority_and_generates_actionable_alert() {
        let (line, alert) = classify_line(
            "p2",
            "Mistral Nemo 12B",
            8081,
            4096,
            ShellStream::Stderr,
            "slot 0: request (8420 tokens) exceeds the available context size (4096 tokens)",
            1,
        );

        assert_eq!(line.level, LogLevel::Error);
        assert_eq!(
            line.error_category,
            Some(ErrorCategory::ContextLimitExceeded)
        );
        let alert = alert.expect("must emit context alert");
        assert_eq!(alert.kind, AlertKind::ContextLimitExceeded);
        assert_eq!(alert.suggested_context_size, Some(8192));
        assert!(alert.guidance.unwrap().contains("-c"));
    }

    #[test]
    fn n_ctx_exceed_variant_also_triggers_context_alert() {
        let (line, alert) = classify_line(
            "p1",
            "Default",
            8080,
            8192,
            ShellStream::Stderr,
            "llama_tokenize_with_context: prompt length 8420 exceeds configured n_ctx (8192). Slot 0 aborted.",
            2,
        );
        assert_eq!(
            line.error_category,
            Some(ErrorCategory::ContextLimitExceeded)
        );
        assert_eq!(alert.unwrap().suggested_context_size, Some(16384));
    }

    #[test]
    fn classifies_oom_model_load_and_port_in_use_lines() {
        let (oom, _) = classify_line(
            "p1",
            "Default",
            8080,
            4096,
            ShellStream::Stderr,
            "ggml_cuda_op: cudaMalloc failed: out of memory",
            1,
        );
        assert_eq!(oom.error_category, Some(ErrorCategory::OutOfMemory));

        let (model_err, _) = classify_line(
            "p1",
            "Default",
            8080,
            4096,
            ShellStream::Stderr,
            "llama_model_load: error loading model: invalid magic",
            2,
        );
        assert_eq!(
            model_err.error_category,
            Some(ErrorCategory::ModelLoadFailed)
        );

        let (port_err, _) = classify_line(
            "p1",
            "Default",
            8080,
            4096,
            ShellStream::Stderr,
            "srv: failed to bind HTTP server socket: address already in use",
            3,
        );
        assert_eq!(port_err.error_category, Some(ErrorCategory::PortInUse));
    }

    #[test]
    fn llama_cpp_w_and_warn_lines_on_stderr_are_always_warn_never_error() {
        let warn_samples = [
            "W load: control-looking token: 128000 '<|begin_of_text|>' was not control-type; this is probably a bug in the model",
            "W llama_kv_cache_init: overridden parameter value",
            "W srv: error: non-fatal probe skipped on stderr",
            "WARN load: kv cache type overridden",
            "warning: failed to set thread affinity",
            "[WARN] high memory fragmentation",
            "load: control-looking token: 151643 '<|endoftext|>' was not control-type",
        ];

        for (idx, sample) in warn_samples.iter().enumerate() {
            let (line, alert) = classify_line(
                "p1",
                "Default",
                8080,
                8192,
                ShellStream::Stderr,
                *sample,
                idx as u64 + 1,
            );
            assert_eq!(
                line.level,
                LogLevel::Warn,
                "expected Warn for sample: {sample}"
            );
            assert_eq!(
                line.error_category, None,
                "unexpected category for: {sample}"
            );
            assert!(alert.is_none(), "unexpected alert for: {sample}");
        }
    }

    #[test]
    fn llama_cpp_e_error_and_fatal_lines_are_error() {
        let (model_fail, model_alert) = classify_line(
            "p1",
            "Default",
            8080,
            8192,
            ShellStream::Stderr,
            "E llama_model_load: failed to load model from C:\\models\\broken.gguf",
            1,
        );
        assert_eq!(model_fail.level, LogLevel::Error);
        assert_eq!(
            model_fail.error_category,
            Some(ErrorCategory::ModelLoadFailed)
        );
        assert!(model_alert.is_some());

        let error_samples = [
            "E srv: unexpected failure during request",
            "ERROR ggml_cuda: failed to initialize device",
            "fatal: CUDA driver version is insufficient",
            "srv: failed to start HTTP listener",
        ];

        for (idx, sample) in error_samples.iter().enumerate() {
            let (line, _) = classify_line(
                "p1",
                "Default",
                8080,
                8192,
                ShellStream::Stderr,
                *sample,
                idx as u64 + 2,
            );
            assert_eq!(
                line.level,
                LogLevel::Error,
                "expected Error for sample: {sample}"
            );
        }
    }

    #[test]
    fn llama_cpp_info_and_debug_lines_on_stderr_are_not_misclassified_as_error() {
        let info_samples = [
            "I main: server is listening on http://127.0.0.1:8080",
            "I load: stderr logging enabled; overridden flags ignored",
            "llama_model_loader: tensor weights transferred to device",
        ];

        for (idx, sample) in info_samples.iter().enumerate() {
            let (line, alert) = classify_line(
                "p1",
                "Default",
                8080,
                8192,
                ShellStream::Stderr,
                *sample,
                idx as u64 + 1,
            );
            assert_eq!(
                line.level,
                LogLevel::Info,
                "expected Info for sample: {sample}"
            );
            assert!(alert.is_none());
        }

        let (debug_line, _) = classify_line(
            "p1",
            "Default",
            8080,
            8192,
            ShellStream::Stderr,
            "D [kv_cache] slot 0 cleared",
            10,
        );
        assert_eq!(debug_line.level, LogLevel::Debug);
    }

    #[test]
    fn context_limit_exceeded_token_triggers_error_and_context_alert() {
        let (line, alert) = classify_line(
            "p1",
            "Default",
            8080,
            8192,
            ShellStream::Stderr,
            "E slot 0: CONTEXT_LIMIT_EXCEEDED: prompt length 10240 exceeds context",
            1,
        );
        assert_eq!(line.level, LogLevel::Error);
        assert_eq!(
            line.error_category,
            Some(ErrorCategory::ContextLimitExceeded)
        );
        let alert = alert.expect("must emit context alert");
        assert_eq!(alert.kind, AlertKind::ContextLimitExceeded);
        assert_eq!(alert.suggested_context_size, Some(16384));
    }
}
