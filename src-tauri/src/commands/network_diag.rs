use std::error::Error;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::net::{lookup_host, TcpStream};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkDiagnoseRequest {
    pub host: String,
    pub port: Option<u16>,
    pub url: Option<String>,
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkDiagnoseResult {
    pub target: String,
    pub steps: Vec<NetworkDiagnoseStep>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkDiagnoseStep {
    pub name: String,
    pub target: String,
    pub status: String,
    pub elapsed_ms: u128,
    pub detail: String,
}

#[tauri::command]
pub async fn network_diagnose(request: NetworkDiagnoseRequest) -> Result<NetworkDiagnoseResult, String> {
    let host = request.host.trim().to_string();
    if host.is_empty() {
        return Err("Host is required".to_string());
    }

    let timeout = Duration::from_secs(request.timeout_secs.unwrap_or(5).clamp(1, 60));
    let mut steps = Vec::new();
    steps.push(dns_step(&host, request.port.unwrap_or(80), timeout).await);
    steps.push(tcp_step(&host, request.port, timeout).await);
    steps.push(tls_info_step(request.url.as_deref()));
    steps.push(http_step(request.url.as_deref(), timeout).await);

    Ok(NetworkDiagnoseResult { target: host, steps })
}

fn tls_info_step(url: Option<&str>) -> NetworkDiagnoseStep {
    let Some(url) = url.map(str::trim).filter(|url| !url.is_empty()) else {
        return skipped_step("TLS", "", "URL is empty");
    };
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return skipped_step("TLS", url, "URL is invalid");
    };
    let target = http_target(url).unwrap_or_else(|| url.to_string());
    match parsed.scheme() {
        "https" => NetworkDiagnoseStep {
            name: "TLS".to_string(),
            target,
            status: "ok".to_string(),
            elapsed_ms: 0,
            detail: "HTTPS URL; TLS handshake is checked by the HTTP step".to_string(),
        },
        "http" => NetworkDiagnoseStep {
            name: "TLS".to_string(),
            target,
            status: "skipped".to_string(),
            elapsed_ms: 0,
            detail: "Plain HTTP URL; no TLS handshake".to_string(),
        },
        scheme => NetworkDiagnoseStep {
            name: "TLS".to_string(),
            target,
            status: "skipped".to_string(),
            elapsed_ms: 0,
            detail: format!("URL scheme is {scheme}; TLS details only apply to HTTPS"),
        },
    }
}

async fn dns_step(host: &str, port: u16, timeout: Duration) -> NetworkDiagnoseStep {
    timed_step("DNS", host.to_string(), async {
        let addrs = tokio::time::timeout(timeout, lookup_host((host, port)))
            .await
            .map_err(|_| format!("DNS timed out after {}s", timeout.as_secs()))?
            .map_err(|e| format!("DNS failed: {e}"))?
            .map(|addr| addr.ip().to_string())
            .collect::<Vec<_>>();
        let mut unique = addrs;
        unique.sort();
        unique.dedup();
        Ok(if unique.is_empty() { "No address returned".to_string() } else { unique.join(", ") })
    })
    .await
}

async fn tcp_step(host: &str, port: Option<u16>, timeout: Duration) -> NetworkDiagnoseStep {
    let Some(port) = port else {
        return skipped_step("TCP", "", "Port is empty");
    };
    let target = format!("{host}:{port}");
    timed_step("TCP", target.clone(), async {
        tokio::time::timeout(timeout, TcpStream::connect((host, port)))
            .await
            .map_err(|_| format!("TCP timed out after {}s", timeout.as_secs()))?
            .map_err(|e| format!("TCP failed: {e}"))?;
        Ok("TCP connected".to_string())
    })
    .await
}

async fn http_step(url: Option<&str>, timeout: Duration) -> NetworkDiagnoseStep {
    let Some(url) = url.map(str::trim).filter(|url| !url.is_empty()) else {
        return skipped_step("HTTP", "", "URL is empty");
    };
    let target = http_target(url).unwrap_or_else(|| url.to_string());
    timed_step("HTTP", target, async {
        let client =
            reqwest::Client::builder().timeout(timeout).build().map_err(|e| format!("HTTP client failed: {e}"))?;
        let response = client.get(url).send().await.map_err(describe_http_error)?;
        Ok(format!("{} {}", response.status().as_u16(), response.status().canonical_reason().unwrap_or("")))
    })
    .await
}

fn http_target(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    let port = parsed.port_or_known_default()?;
    Some(format!("{host}:{port}"))
}

fn describe_http_error(error: reqwest::Error) -> String {
    let mut detail = if error.is_timeout() {
        "HTTP timed out".to_string()
    } else if error.is_connect() {
        "HTTP connect failed".to_string()
    } else if error.is_builder() {
        "HTTP request is invalid".to_string()
    } else {
        "HTTP failed".to_string()
    };
    detail.push_str(&format!(": {error}"));

    let mut source = error.source();
    while let Some(cause) = source {
        detail.push_str(&format!("\ncaused by: {cause}"));
        source = cause.source();
    }
    let lower = detail.to_lowercase();
    if lower.contains("tls")
        || lower.contains("certificate")
        || lower.contains("cert")
        || lower.contains("handshake")
        || lower.contains("unknownissuer")
        || lower.contains("invalid peer certificate")
    {
        detail.push_str("\nTLS hint: check certificate trust, SNI/host name, protocol version, or use HTTP if this endpoint is not HTTPS.");
    }
    detail
}

async fn timed_step<F>(name: &str, target: String, future: F) -> NetworkDiagnoseStep
where
    F: std::future::Future<Output = Result<String, String>>,
{
    let started = Instant::now();
    match future.await {
        Ok(detail) => NetworkDiagnoseStep {
            name: name.to_string(),
            target,
            status: "ok".to_string(),
            elapsed_ms: started.elapsed().as_millis(),
            detail,
        },
        Err(detail) => NetworkDiagnoseStep {
            name: name.to_string(),
            target,
            status: "error".to_string(),
            elapsed_ms: started.elapsed().as_millis(),
            detail,
        },
    }
}

fn skipped_step(name: &str, target: &str, detail: &str) -> NetworkDiagnoseStep {
    NetworkDiagnoseStep {
        name: name.to_string(),
        target: target.to_string(),
        status: "skipped".to_string(),
        elapsed_ms: 0,
        detail: detail.to_string(),
    }
}
