use crate::domain::config::{ApiError, ApiErrorCode};
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Ok,
    Loading,
    Error(String),
    Unreachable,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HealthCheckResult {
    pub healthy: bool,
    pub http_status: Option<u16>,
    pub raw_status: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct InstanceTelemetry {
    pub tokens_per_sec: f64,
    pub ttft_ms: Option<f64>,
    pub slots_active: u16,
    pub slots_total: u16,
    pub kv_cache_ratio: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EraseSlotResult {
    pub id_slot: u16,
    pub n_erased: u64,
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait HealthProbe: Send + Sync {
    fn check_health(&self, port: u16) -> BoxFuture<'_, HealthCheckResult>;
    fn fetch_telemetry(&self, port: u16) -> BoxFuture<'_, Option<InstanceTelemetry>>;
    fn erase_slot(
        &self,
        port: u16,
        slot_id: u16,
    ) -> BoxFuture<'_, Result<EraseSlotResult, ApiError>>;
}

pub struct HttpHealthProbe {
    client: reqwest::Client,
}

impl Default for HttpHealthProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpHealthProbe {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_millis(1200))
            .build()
            .expect("reqwest local client");
        Self { client }
    }
}

impl HealthProbe for HttpHealthProbe {
    fn check_health(&self, port: u16) -> BoxFuture<'_, HealthCheckResult> {
        Box::pin(async move {
            let url = format!("http://127.0.0.1:{port}/health");
            let started = Instant::now();
            match self.client.get(&url).send().await {
                Ok(resp) => {
                    let status_code = resp.status().as_u16();
                    let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
                    let body: serde_json::Value = resp.json().await.unwrap_or_default();
                    let status_str = body
                        .get("status")
                        .and_then(|s| s.as_str())
                        .unwrap_or("unknown")
                        .to_string();
                    let healthy = status_code == 200 && status_str == "ok";
                    HealthCheckResult {
                        healthy,
                        http_status: Some(status_code),
                        raw_status: status_str,
                        latency_ms,
                    }
                }
                Err(_) => HealthCheckResult {
                    healthy: false,
                    http_status: None,
                    raw_status: "unreachable".to_string(),
                    latency_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
                },
            }
        })
    }

    fn fetch_telemetry(&self, port: u16) -> BoxFuture<'_, Option<InstanceTelemetry>> {
        Box::pin(async move {
            let metrics_url = format!("http://127.0.0.1:{port}/metrics");
            let slots_url = format!("http://127.0.0.1:{port}/slots");

            let metrics_text = match self.client.get(&metrics_url).send().await {
                Ok(r) if r.status().is_success() => r.text().await.ok(),
                _ => None,
            };

            let slots_json = match self.client.get(&slots_url).send().await {
                Ok(r) if r.status().is_success() => r.json::<serde_json::Value>().await.ok(),
                _ => None,
            };

            if metrics_text.is_none() && slots_json.is_none() {
                return None;
            }

            let mut telemetry = metrics_text
                .as_deref()
                .map(parse_prometheus_metrics)
                .unwrap_or_default();

            if let Some(slots) = slots_json.as_ref().and_then(|v| v.as_array()) {
                telemetry.slots_total = u16::try_from(slots.len()).unwrap_or(0);
                telemetry.slots_active = u16::try_from(
                    slots
                        .iter()
                        .filter(|s| {
                            s.get("is_processing")
                                .and_then(|b| b.as_bool())
                                .unwrap_or(false)
                                || s.get("state").and_then(|n| n.as_u64()).unwrap_or(0) > 0
                        })
                        .count(),
                )
                .unwrap_or(0);
            }

            Some(telemetry)
        })
    }

    fn erase_slot(
        &self,
        port: u16,
        slot_id: u16,
    ) -> BoxFuture<'_, Result<EraseSlotResult, ApiError>> {
        Box::pin(async move {
            let url = format!("http://127.0.0.1:{port}/slots/{slot_id}?action=erase");
            let resp = self.client.post(&url).send().await.map_err(|e| {
                ApiError::new(
                    ApiErrorCode::ProcessSpawnFailed,
                    format!("Falha ao limpar KV cache na porta {port}: {e}"),
                )
            })?;

            if !resp.status().is_success() {
                return Err(ApiError::new(
                    ApiErrorCode::ValidationError,
                    format!(
                        "O servidor na porta {port} retornou HTTP {} ao limpar o slot {slot_id}.",
                        resp.status()
                    ),
                ));
            }

            let body: serde_json::Value = resp.json().await.unwrap_or_default();
            Ok(EraseSlotResult {
                id_slot: u16::try_from(
                    body.get("id_slot")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(slot_id as u64),
                )
                .unwrap_or(slot_id),
                n_erased: body.get("n_erased").and_then(|v| v.as_u64()).unwrap_or(0),
            })
        })
    }
}

pub fn parse_prometheus_metrics(text: &str) -> InstanceTelemetry {
    let mut telemetry = InstanceTelemetry::default();
    let mut prompt_tps: Option<f64> = None;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(metric) = parts.next() else {
            continue;
        };
        let Some(val_str) = parts.next() else {
            continue;
        };
        let Ok(val) = val_str.parse::<f64>() else {
            continue;
        };

        let key = metric.split('{').next().unwrap_or(metric);
        match key {
            "llamacpp:predicted_tokens_seconds" => telemetry.tokens_per_sec = val,
            "llamacpp:prompt_tokens_seconds" => prompt_tps = Some(val),
            "llamacpp:kv_cache_usage_ratio" => telemetry.kv_cache_ratio = val.clamp(0.0, 1.0),
            "llamacpp:requests_processing" => {
                telemetry.slots_active = val.max(0.0).round() as u16;
            }
            _ => {}
        }
    }

    if let Some(p_tps) = prompt_tps {
        if p_tps > 0.0 {
            // Rough TTFT indicator in ms per 100 prompt tokens when server reports prompt throughput
            telemetry.ttft_ms = Some((100.0 / p_tps) * 1000.0);
        }
    }

    telemetry
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_llamacpp_prometheus_metrics() {
        let sample = r#"
# HELP llamacpp:predicted_tokens_seconds Average generation throughput
llamacpp:predicted_tokens_seconds 48.2
llamacpp:prompt_tokens_seconds 704.2
llamacpp:kv_cache_usage_ratio 0.42
llamacpp:requests_processing 2
"#;
        let t = parse_prometheus_metrics(sample);
        assert!((t.tokens_per_sec - 48.2).abs() < 0.01);
        assert!((t.kv_cache_ratio - 0.42).abs() < 0.01);
        assert_eq!(t.slots_active, 2);
        assert!(t.ttft_ms.unwrap() > 100.0);
    }
}
