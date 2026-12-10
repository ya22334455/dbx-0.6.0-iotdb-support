use std::collections::BTreeMap;
use std::path::Path as FsPath;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures::StreamExt;
use tokio::io::AsyncWriteExt;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::Client as HttpClient;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::connection::ConnectionConfig;

#[derive(Clone)]
pub struct S3Connection {
    pub config: ConnectionConfig,
    pub endpoint: String,
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
    pub path_style: bool,
    pub default_bucket: Option<String>,
    http: HttpClient,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3BucketInfo {
    pub name: String,
    pub creation_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3ObjectEntry {
    pub key: String,
    pub name: String,
    pub is_prefix: bool,
    pub size: Option<u64>,
    pub last_modified: Option<String>,
    pub etag: Option<String>,
    pub storage_class: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3ListObjectsResult {
    pub bucket: String,
    pub prefix: String,
    pub delimiter: String,
    pub entries: Vec<S3ObjectEntry>,
    pub is_truncated: bool,
    pub next_continuation_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3ListObjectsOptions {
    pub bucket: String,
    pub prefix: Option<String>,
    pub delimiter: Option<String>,
    pub max_keys: Option<i32>,
    pub continuation_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3ObjectContent {
    pub bucket: String,
    pub key: String,
    pub content_base64: String,
    pub bytes: usize,
    pub truncated: bool,
    pub content_type: Option<String>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3GetObjectOptions {
    pub bucket: String,
    pub key: String,
    pub max_bytes: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3PresignGetRequest {
    pub bucket: String,
    pub key: String,
    pub expires_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3PresignGetResult {
    pub url: String,
    pub expires_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3PutObjectRequest {
    pub bucket: String,
    pub key: String,
    pub content_base64: String,
    pub content_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3DeleteObjectRequest {
    pub bucket: String,
    pub key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3DownloadObjectRequest {
    pub bucket: String,
    pub key: String,
    pub path: String,
    #[serde(default)]
    pub transfer_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3DownloadObjectResult {
    pub bucket: String,
    pub key: String,
    pub path: String,
    pub bytes: u64,
    pub content_type: Option<String>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3TransferProgress {
    pub transfer_id: String,
    pub connection_id: String,
    pub direction: String,
    pub remote_path: String,
    pub local_path: String,
    pub bytes_transferred: u64,
    pub total_bytes: Option<u64>,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct S3CreatePrefixRequest {
    pub bucket: String,
    pub prefix: String,
}

pub async fn connect(config: &ConnectionConfig, host: &str, port: u16) -> Result<S3Connection, String> {
    let endpoint = build_endpoint(config, host, port)?;
    let region = s3_region(config);
    let access_key = config.username.trim().to_string();
    let secret_key = config.password.clone();
    if access_key.is_empty() {
        return Err("S3 access key (username) is required".to_string());
    }
    if secret_key.is_empty() {
        return Err("S3 secret key (password) is required".to_string());
    }
    let path_style = s3_path_style(config);
    let default_bucket =
        config.effective_database().map(str::trim).filter(|value| !value.is_empty()).map(str::to_string);
    let timeout = Duration::from_secs(config.effective_connect_timeout_secs().max(1));
    let accept_invalid = s3_accept_invalid_certs(config);
    let mut builder = HttpClient::builder()
        .connect_timeout(timeout)
        .timeout(Duration::from_secs(config.effective_query_timeout_secs().max(timeout.as_secs()).max(30)))
        .danger_accept_invalid_certs(accept_invalid);
    if is_loopback_endpoint(&endpoint) {
        builder = builder.no_proxy();
    }
    let http = builder.build().map_err(|error| format!("S3 HTTP client create failed: {error}"))?;
    let connection = S3Connection {
        config: config.clone(),
        endpoint,
        region,
        access_key,
        secret_key,
        path_style,
        default_bucket,
        http,
    };
    list_buckets(&connection).await?;
    Ok(connection)
}

pub async fn list_buckets(connection: &S3Connection) -> Result<Vec<S3BucketInfo>, String> {
    let target = service_target(connection)?;
    let (status, body, _) = signed_request(connection, "GET", &target, &[], None, None).await?;
    if !(200..300).contains(&status) {
        return Err(format_s3_error("ListBuckets", status, &body));
    }
    Ok(parse_list_buckets_xml(&body))
}

pub async fn list_objects(
    connection: &S3Connection,
    options: S3ListObjectsOptions,
) -> Result<S3ListObjectsResult, String> {
    let bucket = options.bucket.trim();
    ensure_bucket_name(bucket)?;
    let prefix = options.prefix.unwrap_or_default();
    let delimiter = options.delimiter.unwrap_or_else(|| "/".to_string());
    let max_keys = options.max_keys.unwrap_or(1000).clamp(1, 1000);
    let mut query = vec![("list-type".to_string(), "2".to_string()), ("max-keys".to_string(), max_keys.to_string())];
    if !prefix.is_empty() {
        query.push(("prefix".to_string(), prefix.clone()));
    }
    if !delimiter.is_empty() {
        query.push(("delimiter".to_string(), delimiter.clone()));
    }
    if let Some(token) = options.continuation_token.filter(|value| !value.trim().is_empty()) {
        query.push(("continuation-token".to_string(), token));
    }
    let target = bucket_target(connection, bucket, None)?;
    let (status, body, _) = signed_request(connection, "GET", &target, &query, None, None).await?;
    if !(200..300).contains(&status) {
        return Err(format_s3_error("ListObjectsV2", status, &body));
    }
    let mut result = parse_list_objects_xml(bucket, &prefix, &delimiter, &body);
    result.entries.sort_by(|left, right| {
        right
            .is_prefix
            .cmp(&left.is_prefix)
            .then_with(|| left.key.to_lowercase().cmp(&right.key.to_lowercase()))
            .then_with(|| left.key.cmp(&right.key))
    });
    Ok(result)
}

pub async fn get_object(connection: &S3Connection, options: S3GetObjectOptions) -> Result<S3ObjectContent, String> {
    let bucket = options.bucket.trim();
    let key = options.key.trim();
    ensure_bucket_name(bucket)?;
    ensure_object_key(key)?;
    let max_bytes = options.max_bytes.unwrap_or(2 * 1024 * 1024).clamp(1, 16 * 1024 * 1024);
    let target = bucket_target(connection, bucket, Some(key))?;
    let (status, body_bytes, headers) =
        signed_request_bytes(connection, "GET", &target, &[], None, None, Some(max_bytes + 1)).await?;
    if !(200..300).contains(&status) {
        let body = String::from_utf8_lossy(&body_bytes).to_string();
        return Err(format_s3_error("GetObject", status, &body));
    }
    let truncated = body_bytes.len() > max_bytes;
    let content = if truncated { body_bytes[..max_bytes].to_vec() } else { body_bytes };
    Ok(S3ObjectContent {
        bucket: bucket.to_string(),
        key: key.to_string(),
        bytes: content.len(),
        content_base64: BASE64.encode(&content),
        truncated,
        content_type: header_value(&headers, "content-type"),
        etag: header_value(&headers, "etag"),
        last_modified: header_value(&headers, "last-modified"),
    })
}

pub async fn put_object(connection: &S3Connection, request: S3PutObjectRequest) -> Result<(), String> {
    let bucket = request.bucket.trim();
    let key = request.key.trim();
    ensure_bucket_name(bucket)?;
    ensure_object_key(key)?;
    let payload = if request.content_base64.trim().is_empty() {
        Vec::new()
    } else {
        BASE64
            .decode(request.content_base64.as_bytes())
            .map_err(|error| format!("S3 put object base64 decode failed: {error}"))?
    };
    let target = bucket_target(connection, bucket, Some(key))?;
    let content_type = request
        .content_type
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("application/octet-stream");
    let (status, body, _) =
        signed_request(connection, "PUT", &target, &[], Some(payload.as_slice()), Some(content_type)).await?;
    if !(200..300).contains(&status) {
        return Err(format_s3_error("PutObject", status, &body));
    }
    Ok(())
}

pub async fn delete_object(connection: &S3Connection, request: S3DeleteObjectRequest) -> Result<(), String> {
    let bucket = request.bucket.trim();
    let key = request.key.trim();
    ensure_bucket_name(bucket)?;
    ensure_object_key(key)?;
    let target = bucket_target(connection, bucket, Some(key))?;
    let (status, body, _) = signed_request(connection, "DELETE", &target, &[], None, None).await?;
    if !(200..300).contains(&status) {
        return Err(format_s3_error("DeleteObject", status, &body));
    }
    Ok(())
}

pub async fn presign_get(
    connection: &S3Connection,
    request: S3PresignGetRequest,
) -> Result<S3PresignGetResult, String> {
    let bucket = request.bucket.trim();
    let key = request.key.trim();
    ensure_bucket_name(bucket)?;
    ensure_object_key(key)?;
    let expires_secs = request.expires_secs.clamp(1, 7 * 24 * 3600);
    let target = bucket_target(connection, bucket, Some(key))?;
    let url = presign_url(connection, "GET", &target, expires_secs)?;
    Ok(S3PresignGetResult { url, expires_secs })
}

pub async fn download_object_to_path(
    connection: &S3Connection,
    request: S3DownloadObjectRequest,
) -> Result<S3DownloadObjectResult, String> {
    download_object_to_path_with_progress(connection, "", request, |_| {}).await
}

pub async fn download_object_to_path_with_progress<F>(
    connection: &S3Connection,
    connection_id: &str,
    request: S3DownloadObjectRequest,
    mut on_progress: F,
) -> Result<S3DownloadObjectResult, String>
where
    F: FnMut(S3TransferProgress),
{
    let bucket = request.bucket.trim();
    let key = request.key.trim();
    let path = request.path.trim();
    ensure_bucket_name(bucket)?;
    ensure_object_key(key)?;
    if path.is_empty() {
        return Err("S3 download path is required".to_string());
    }
    if let Some(parent) = FsPath::new(path).parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|error| format!("S3 download create parent dir failed: {error}"))?;
        }
    }
    let transfer_id = request
        .transfer_id
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let remote_path = format!("{bucket}/{key}");
    let emit = |on_progress: &mut F, bytes: u64, total: Option<u64>, status: &str, error: Option<String>| {
        on_progress(S3TransferProgress {
            transfer_id: transfer_id.clone(),
            connection_id: connection_id.to_string(),
            direction: "download".to_string(),
            remote_path: remote_path.clone(),
            local_path: path.to_string(),
            bytes_transferred: bytes,
            total_bytes: total,
            status: status.to_string(),
            error,
        });
    };
    let target = bucket_target(connection, bucket, Some(key))?;
    let response = signed_response(connection, "GET", &target, &[], None, None).await?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        let body = response.text().await.unwrap_or_default();
        let error = format_s3_error("GetObject", status, &body);
        emit(&mut on_progress, 0, None, "error", Some(error.clone()));
        return Err(error);
    }
    let content_type = header_value(response.headers(), "content-type");
    let etag = header_value(response.headers(), "etag");
    let last_modified = header_value(response.headers(), "last-modified");
    let total_bytes = header_value(response.headers(), "content-length").and_then(|value| value.parse::<u64>().ok());
    emit(&mut on_progress, 0, total_bytes, "started", None);
    let mut file =
        tokio::fs::File::create(path).await.map_err(|error| format!("S3 download open file failed: {error}"))?;
    let mut stream = response.bytes_stream();
    let mut total = 0u64;
    let mut last_emit = std::time::Instant::now();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| format!("S3 download stream failed: {error}"))?;
        file.write_all(&chunk).await.map_err(|error| format!("S3 download write failed: {error}"))?;
        total = total.saturating_add(chunk.len() as u64);
        if last_emit.elapsed() >= Duration::from_millis(100) || chunk.len() >= 64 * 1024 {
            emit(&mut on_progress, total, total_bytes, "running", None);
            last_emit = std::time::Instant::now();
        }
    }
    file.flush().await.map_err(|error| format!("S3 download flush failed: {error}"))?;
    emit(&mut on_progress, total, total_bytes.or(Some(total)), "done", None);
    Ok(S3DownloadObjectResult {
        bucket: bucket.to_string(),
        key: key.to_string(),
        path: path.to_string(),
        bytes: total,
        content_type,
        etag,
        last_modified,
    })
}

pub async fn create_prefix(connection: &S3Connection, request: S3CreatePrefixRequest) -> Result<(), String> {
    let bucket = request.bucket.trim();
    let mut prefix = request.prefix.trim().to_string();
    ensure_bucket_name(bucket)?;
    if prefix.is_empty() {
        return Err("S3 prefix is required".to_string());
    }
    if prefix.starts_with('/') {
        return Err("S3 prefix must not start with '/'".to_string());
    }
    if !prefix.ends_with('/') {
        prefix.push('/');
    }
    put_object(
        connection,
        S3PutObjectRequest {
            bucket: bucket.to_string(),
            key: prefix,
            content_base64: String::new(),
            content_type: Some("application/x-directory".to_string()),
        },
    )
    .await
}

fn build_endpoint(config: &ConnectionConfig, host: &str, port: u16) -> Result<String, String> {
    let host = host.trim();
    if host.is_empty() {
        return Err("S3 endpoint host is required".to_string());
    }
    if host.starts_with("http://") || host.starts_with("https://") {
        return Ok(host.trim_end_matches('/').to_string());
    }
    let scheme = if config.ssl { "https" } else { "http" };
    let host_fmt = if host.contains(':') && !host.starts_with('[') { format!("[{host}]") } else { host.to_string() };
    let default_port = if config.ssl { 443 } else { 80 };
    if port == 0 || port == default_port {
        Ok(format!("{scheme}://{host_fmt}"))
    } else {
        Ok(format!("{scheme}://{host_fmt}:{port}"))
    }
}

fn s3_region(config: &ConnectionConfig) -> String {
    url_param(config, &["region", "aws_region", "awsRegion"])
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "us-east-1".to_string())
}

fn s3_path_style(config: &ConnectionConfig) -> bool {
    if let Some(value) = url_param(config, &["path_style", "pathStyle", "force_path_style", "forcePathStyle"]) {
        return parse_bool(&value).unwrap_or(true);
    }
    match config.driver_profile.as_deref().unwrap_or("").to_ascii_lowercase().as_str() {
        "aws" | "amazon" | "s3-aws" => false,
        "minio" | "rustfs" | "generic" | "" => true,
        _ => true,
    }
}

fn s3_accept_invalid_certs(config: &ConnectionConfig) -> bool {
    if let Some(value) =
        url_param(config, &["accept_invalid_certs", "acceptInvalidCerts", "insecure", "tls_insecure", "tlsInsecure"])
    {
        return parse_bool(&value).unwrap_or(false);
    }
    false
}

fn url_param(config: &ConnectionConfig, keys: &[&str]) -> Option<String> {
    let params = config.url_params.as_deref()?.trim().trim_start_matches('?');
    if params.is_empty() {
        return None;
    }
    for item in params.split('&') {
        let Some((key, value)) = item.split_once('=') else {
            continue;
        };
        if keys.iter().any(|candidate| key.eq_ignore_ascii_case(candidate)) {
            return Some(percent_encoding::percent_decode_str(value).decode_utf8_lossy().to_string());
        }
    }
    None
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn is_loopback_endpoint(endpoint: &str) -> bool {
    let host = endpoint
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .trim_matches(|c| c == '[' || c == ']');
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
}

fn ensure_bucket_name(bucket: &str) -> Result<(), String> {
    let bucket = bucket.trim();
    if bucket.is_empty() {
        return Err("S3 bucket is required".to_string());
    }
    if bucket.contains('/') || bucket.contains(' ') {
        return Err(format!("Invalid S3 bucket name: {bucket}"));
    }
    Ok(())
}

fn ensure_object_key(key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("S3 object key is required".to_string());
    }
    if key.starts_with('/') {
        return Err("S3 object key must not start with '/'".to_string());
    }
    Ok(())
}

struct S3RequestTarget {
    host: String,
    url_base: String,
    canonical_uri: String,
}

fn encode_object_key(key: &str) -> String {
    key.split('/')
        .map(|segment| {
            percent_encoding::utf8_percent_encode(segment, percent_encoding::NON_ALPHANUMERIC)
                .to_string()
                .replace("%2D", "-")
                .replace("%2E", ".")
                .replace("%5F", "_")
                .replace("%7E", "~")
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn service_target(connection: &S3Connection) -> Result<S3RequestTarget, String> {
    Ok(S3RequestTarget {
        host: host_header(&connection.endpoint)?,
        url_base: connection.endpoint.trim_end_matches('/').to_string(),
        canonical_uri: "/".to_string(),
    })
}

fn bucket_target(connection: &S3Connection, bucket: &str, object_key: Option<&str>) -> Result<S3RequestTarget, String> {
    let encoded_key = object_key.map(encode_object_key).filter(|value| !value.is_empty());
    if connection.path_style {
        let canonical_uri = match encoded_key {
            Some(key) => format!("/{bucket}/{key}"),
            None => format!("/{bucket}"),
        };
        Ok(S3RequestTarget {
            host: host_header(&connection.endpoint)?,
            url_base: connection.endpoint.trim_end_matches('/').to_string(),
            canonical_uri,
        })
    } else {
        let host = virtual_host(&connection.endpoint, bucket)?;
        let scheme = if connection.endpoint.starts_with("https://") { "https" } else { "http" };
        let canonical_uri = match encoded_key {
            Some(key) => format!("/{key}"),
            None => "/".to_string(),
        };
        Ok(S3RequestTarget { host: host.clone(), url_base: format!("{scheme}://{host}"), canonical_uri })
    }
}

fn virtual_host(endpoint: &str, bucket: &str) -> Result<String, String> {
    let host = host_header(endpoint)?;
    Ok(format!("{bucket}.{host}"))
}

async fn signed_request(
    connection: &S3Connection,
    method: &str,
    target: &S3RequestTarget,
    query: &[(String, String)],
    payload: Option<&[u8]>,
    content_type: Option<&str>,
) -> Result<(u16, String, HeaderMap), String> {
    let (status, bytes, headers) =
        signed_request_bytes(connection, method, target, query, payload, content_type, None).await?;
    Ok((status, String::from_utf8_lossy(&bytes).to_string(), headers))
}

async fn signed_request_bytes(
    connection: &S3Connection,
    method: &str,
    target: &S3RequestTarget,
    query: &[(String, String)],
    payload: Option<&[u8]>,
    content_type: Option<&str>,
    max_read: Option<usize>,
) -> Result<(u16, Vec<u8>, HeaderMap), String> {
    let response = signed_response(connection, method, target, query, payload, content_type).await?;
    let status = response.status().as_u16();
    let response_headers = response.headers().clone();
    let mut bytes = response.bytes().await.map_err(|error| format!("S3 response body read failed: {error}"))?.to_vec();
    if let Some(limit) = max_read {
        if bytes.len() > limit {
            bytes.truncate(limit);
        }
    }
    Ok((status, bytes, response_headers))
}

async fn signed_response(
    connection: &S3Connection,
    method: &str,
    target: &S3RequestTarget,
    query: &[(String, String)],
    payload: Option<&[u8]>,
    content_type: Option<&str>,
) -> Result<reqwest::Response, String> {
    let payload = payload.unwrap_or(b"");
    let payload_hash = hex_sha256(payload);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|error| format!("S3 clock error: {error}"))?;
    let datetime = chrono::DateTime::from_timestamp(now.as_secs() as i64, 0)
        .ok_or_else(|| "S3 invalid timestamp".to_string())?
        .naive_utc();
    let amz_date = datetime.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = datetime.format("%Y%m%d").to_string();
    let mut headers = BTreeMap::new();
    headers.insert("host".to_string(), target.host.clone());
    headers.insert("x-amz-content-sha256".to_string(), payload_hash.clone());
    headers.insert("x-amz-date".to_string(), amz_date.clone());
    if let Some(content_type) = content_type {
        headers.insert("content-type".to_string(), content_type.to_string());
    }
    let canonical_query = canonical_query_string(query);
    let canonical_headers =
        headers.iter().map(|(key, value)| format!("{}:{}", key, value.trim())).collect::<Vec<_>>().join("\n");
    let signed_headers = headers.keys().cloned().collect::<Vec<_>>().join(";");
    let canonical_request = format!(
        "{method}\n{}\n{canonical_query}\n{canonical_headers}\n\n{signed_headers}\n{payload_hash}",
        target.canonical_uri
    );
    let credential_scope = format!("{date_stamp}/{}/s3/aws4_request", connection.region);
    let string_to_sign =
        format!("AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{}", hex_sha256(canonical_request.as_bytes()));
    let signing_key = signing_key(&connection.secret_key, &date_stamp, &connection.region, "s3")?;
    let signature = hex_hmac(&signing_key, string_to_sign.as_bytes())?;
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{credential_scope}, SignedHeaders={signed_headers}, Signature={signature}",
        connection.access_key
    );

    let url = if canonical_query.is_empty() {
        format!("{}{}", target.url_base, target.canonical_uri)
    } else {
        format!("{}{}?{}", target.url_base, target.canonical_uri, canonical_query)
    };
    let mut req = match method {
        "GET" => connection.http.get(&url),
        "PUT" => connection.http.put(&url),
        "DELETE" => connection.http.delete(&url),
        "HEAD" => connection.http.head(&url),
        other => return Err(format!("Unsupported S3 method: {other}")),
    };
    for (key, value) in &headers {
        let name =
            HeaderName::from_bytes(key.as_bytes()).map_err(|error| format!("S3 invalid header name {key}: {error}"))?;
        let header_value =
            HeaderValue::from_str(value).map_err(|error| format!("S3 invalid header value for {key}: {error}"))?;
        req = req.header(name, header_value);
    }
    let auth_value =
        HeaderValue::from_str(&authorization).map_err(|error| format!("S3 invalid authorization header: {error}"))?;
    req = req.header(HeaderName::from_static("authorization"), auth_value);
    if method == "PUT" {
        req = req.body(payload.to_vec());
    }
    req.send().await.map_err(|error| format!("S3 request failed: {error}"))
}

fn presign_url(
    connection: &S3Connection,
    method: &str,
    target: &S3RequestTarget,
    expires_secs: u64,
) -> Result<String, String> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|error| format!("S3 clock error: {error}"))?;
    let datetime = chrono::DateTime::from_timestamp(now.as_secs() as i64, 0)
        .ok_or_else(|| "S3 invalid timestamp".to_string())?
        .naive_utc();
    let amz_date = datetime.format("%Y%m%dT%H%M%SZ").to_string();
    let date_stamp = datetime.format("%Y%m%d").to_string();
    let host = &target.host;
    let credential_scope = format!("{date_stamp}/{}/s3/aws4_request", connection.region);
    let credential = format!("{}/{}", connection.access_key, credential_scope);
    let mut query = vec![
        ("X-Amz-Algorithm".to_string(), "AWS4-HMAC-SHA256".to_string()),
        ("X-Amz-Credential".to_string(), credential),
        ("X-Amz-Date".to_string(), amz_date.clone()),
        ("X-Amz-Expires".to_string(), expires_secs.to_string()),
        ("X-Amz-SignedHeaders".to_string(), "host".to_string()),
    ];
    let canonical_query = canonical_query_string(&query);
    let canonical_request = format!(
        "{method}
{}
{canonical_query}
host:{host}

host
UNSIGNED-PAYLOAD",
        target.canonical_uri
    );
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256
{amz_date}
{credential_scope}
{}",
        hex_sha256(canonical_request.as_bytes())
    );
    let signing_key = signing_key(&connection.secret_key, &date_stamp, &connection.region, "s3")?;
    let signature = hex_hmac(&signing_key, string_to_sign.as_bytes())?;
    query.push(("X-Amz-Signature".to_string(), signature));
    let final_query = canonical_query_string(&query);
    Ok(format!("{}{}?{}", target.url_base, target.canonical_uri, final_query))
}

fn host_header(endpoint: &str) -> Result<String, String> {
    let without_scheme = endpoint
        .strip_prefix("https://")
        .or_else(|| endpoint.strip_prefix("http://"))
        .ok_or_else(|| format!("Invalid S3 endpoint: {endpoint}"))?;
    Ok(without_scheme.split('/').next().unwrap_or(without_scheme).to_string())
}

fn canonical_query_string(query: &[(String, String)]) -> String {
    let mut items = query
        .iter()
        .map(|(key, value)| {
            (
                percent_encoding::utf8_percent_encode(key, percent_encoding::NON_ALPHANUMERIC)
                    .to_string()
                    .replace("%2D", "-")
                    .replace("%2E", ".")
                    .replace("%5F", "_")
                    .replace("%7E", "~"),
                percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC)
                    .to_string()
                    .replace("%2D", "-")
                    .replace("%2E", ".")
                    .replace("%5F", "_")
                    .replace("%7E", "~"),
            )
        })
        .collect::<Vec<_>>();
    items.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    items.into_iter().map(|(key, value)| format!("{key}={value}")).collect::<Vec<_>>().join("&")
}

fn signing_key(secret: &str, date_stamp: &str, region: &str, service: &str) -> Result<Vec<u8>, String> {
    let k_date = hmac_sha256(format!("AWS4{secret}").as_bytes(), date_stamp.as_bytes())?;
    let k_region = hmac_sha256(&k_date, region.as_bytes())?;
    let k_service = hmac_sha256(&k_region, service.as_bytes())?;
    hmac_sha256(&k_service, b"aws4_request")
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    const BLOCK_SIZE: usize = 64;
    let mut key_block = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let hashed = Sha256::digest(key);
        key_block[..hashed.len()].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    Ok(outer.finalize().to_vec())
}

fn hex_hmac(key: &[u8], data: &[u8]) -> Result<String, String> {
    Ok(hex_encode(&hmac_sha256(key, data)?))
}

fn hex_sha256(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex_encode(&hasher.finalize())
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

fn header_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers.get(name).and_then(|value| value.to_str().ok()).map(|value| value.to_string())
}

fn format_s3_error(action: &str, status: u16, body: &str) -> String {
    let code = xml_tag_text(body, "Code").unwrap_or_default();
    let message = xml_tag_text(body, "Message").unwrap_or_else(|| body.trim().to_string());
    if code.is_empty() {
        format!("S3 {action} failed ({status}): {message}")
    } else {
        format!("S3 {action} failed ({status}) [{code}]: {message}")
    }
}

fn parse_list_buckets_xml(body: &str) -> Vec<S3BucketInfo> {
    let mut buckets = Vec::new();
    for block in xml_blocks(body, "Bucket") {
        let name = xml_tag_text(&block, "Name").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        buckets.push(S3BucketInfo { name, creation_date: xml_tag_text(&block, "CreationDate") });
    }
    buckets.sort_by(|left, right| {
        left.name.to_lowercase().cmp(&right.name.to_lowercase()).then_with(|| left.name.cmp(&right.name))
    });
    buckets
}

fn parse_list_objects_xml(bucket: &str, prefix: &str, delimiter: &str, body: &str) -> S3ListObjectsResult {
    let mut entries = Vec::new();
    for block in xml_blocks(body, "CommonPrefixes") {
        let key = xml_tag_text(&block, "Prefix").unwrap_or_default();
        if key.is_empty() || key == prefix {
            continue;
        }
        entries.push(S3ObjectEntry {
            name: display_name_for_key(&key, prefix, true),
            key,
            is_prefix: true,
            size: None,
            last_modified: None,
            etag: None,
            storage_class: None,
        });
    }
    for block in xml_blocks(body, "Contents") {
        let key = xml_tag_text(&block, "Key").unwrap_or_default();
        if key.is_empty() || key == prefix {
            continue;
        }
        entries.push(S3ObjectEntry {
            name: display_name_for_key(&key, prefix, false),
            key,
            is_prefix: false,
            size: xml_tag_text(&block, "Size").and_then(|value| value.parse::<u64>().ok()),
            last_modified: xml_tag_text(&block, "LastModified"),
            etag: xml_tag_text(&block, "ETag").map(|value| value.trim_matches('"').to_string()),
            storage_class: xml_tag_text(&block, "StorageClass"),
        });
    }
    let is_truncated =
        xml_tag_text(body, "IsTruncated").map(|value| value.eq_ignore_ascii_case("true")).unwrap_or(false);
    S3ListObjectsResult {
        bucket: bucket.to_string(),
        prefix: prefix.to_string(),
        delimiter: delimiter.to_string(),
        entries,
        is_truncated,
        next_continuation_token: xml_tag_text(body, "NextContinuationToken"),
    }
}

fn display_name_for_key(key: &str, prefix: &str, is_prefix: bool) -> String {
    let mut name = key.strip_prefix(prefix).unwrap_or(key).to_string();
    if is_prefix {
        name = name.trim_end_matches('/').to_string();
    }
    if let Some(idx) = name.rfind('/') {
        name = name[idx + 1..].to_string();
    }
    if name.is_empty() {
        key.to_string()
    } else {
        name
    }
}

fn xml_blocks(body: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(start) = rest.find(&open) {
        let after = &rest[start + open.len()..];
        if let Some(end) = after.find(&close) {
            out.push(after[..end].to_string());
            rest = &after[end + close.len()..];
        } else {
            break;
        }
    }
    out
}

fn xml_tag_text(body: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = body.find(&open)? + open.len();
    let end = body[start..].find(&close)? + start;
    let value = body[start..end].trim();
    if value.is_empty() {
        None
    } else {
        Some(
            value
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&")
                .replace("&quot;", "\"")
                .replace("&apos;", "'"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::connection::DatabaseType;

    fn test_config() -> ConnectionConfig {
        ConnectionConfig {
            id: "s3".to_string(),
            name: "S3".to_string(),
            db_type: DatabaseType::S3,
            driver_profile: None,
            driver_label: None,
            url_params: None,
            host: "127.0.0.1".to_string(),
            port: 9000,
            username: "ak".to_string(),
            password: "sk".to_string(),
            database: None,
            visible_databases: None,
            attached_databases: Vec::new(),
            color: None,
            environment: None,
            transport_layers: Vec::new(),
            connect_timeout_secs: 5,
            query_timeout_secs: 30,
            ssl: false,
            ca_cert_path: String::new(),
            sysdba: false,
            oracle_connection_type: None,
            connection_string: None,
            redis_connection_mode: None,
            redis_sentinel_master: String::new(),
            redis_sentinel_nodes: String::new(),
            redis_sentinel_username: String::new(),
            redis_sentinel_password: String::new(),
            redis_sentinel_tls: false,
            redis_cluster_nodes: String::new(),
            external_config: None,
            jdbc_driver_class: None,
            jdbc_driver_paths: Vec::new(),
            one_time: false,
        }
    }

    #[test]
    fn encodes_object_key_segments() {
        assert_eq!(encode_object_key("a/b c"), "a/b%20c");
    }

    #[test]
    fn path_style_bucket_target_includes_bucket() {
        let connection = S3Connection {
            config: test_config(),
            endpoint: "http://127.0.0.1:9000".to_string(),
            region: "us-east-1".to_string(),
            access_key: "ak".to_string(),
            secret_key: "sk".to_string(),
            path_style: true,
            default_bucket: None,
            http: HttpClient::new(),
        };
        let target = bucket_target(&connection, "demo", Some("a/b")).unwrap();
        assert_eq!(target.canonical_uri, "/demo/a/b");
        assert_eq!(target.host, "127.0.0.1:9000");
        assert_eq!(target.url_base, "http://127.0.0.1:9000");
    }

    #[test]
    fn virtual_host_bucket_target_uses_bucket_host() {
        let connection = S3Connection {
            config: test_config(),
            endpoint: "https://s3.us-east-1.amazonaws.com".to_string(),
            region: "us-east-1".to_string(),
            access_key: "ak".to_string(),
            secret_key: "sk".to_string(),
            path_style: false,
            default_bucket: None,
            http: HttpClient::new(),
        };
        let target = bucket_target(&connection, "demo", Some("a/b")).unwrap();
        assert_eq!(target.canonical_uri, "/a/b");
        assert_eq!(target.host, "demo.s3.us-east-1.amazonaws.com");
        assert_eq!(target.url_base, "https://demo.s3.us-east-1.amazonaws.com");
    }

    #[test]
    fn parses_list_buckets_xml() {
        let xml = r#"
        <ListAllMyBucketsResult>
          <Buckets>
            <Bucket><Name>alpha</Name><CreationDate>2024-01-01T00:00:00.000Z</CreationDate></Bucket>
            <Bucket><Name>beta</Name></Bucket>
          </Buckets>
        </ListAllMyBucketsResult>
        "#;
        let buckets = parse_list_buckets_xml(xml);
        assert_eq!(buckets.len(), 2);
        assert_eq!(buckets[0].name, "alpha");
        assert_eq!(buckets[1].name, "beta");
    }

    #[test]
    fn parses_list_objects_xml_with_prefixes() {
        let xml = r#"
        <ListBucketResult>
          <IsTruncated>false</IsTruncated>
          <CommonPrefixes><Prefix>logs/</Prefix></CommonPrefixes>
          <Contents>
            <Key>logs/a.txt</Key>
            <Size>12</Size>
            <ETag>"abc"</ETag>
            <LastModified>2024-01-02T00:00:00.000Z</LastModified>
            <StorageClass>STANDARD</StorageClass>
          </Contents>
        </ListBucketResult>
        "#;
        let result = parse_list_objects_xml("demo", "logs/", "/", xml);
        assert_eq!(result.entries.len(), 1);
        assert!(result.entries[0].is_prefix || result.entries.iter().any(|e| e.key == "logs/a.txt"));
    }
}
