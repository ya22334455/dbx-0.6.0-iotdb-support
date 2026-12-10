use std::sync::Arc;
use std::time::Duration;

use futures::{stream, StreamExt, TryStreamExt};
use rdkafka::admin::{AdminClient, AdminOptions, NewTopic, ResourceSpecifier, TopicReplication};
use rdkafka::client::DefaultClientContext;
use rdkafka::config::ClientConfig;
use rdkafka::consumer::{BaseConsumer, Consumer};
use rdkafka::message::{Headers, Message, OwnedHeaders};
use rdkafka::producer::{FutureProducer, FutureRecord};
use rdkafka::types::RDKafkaErrorCode;
use rdkafka::{Offset, TopicPartitionList};
use serde::{Deserialize, Serialize};

use crate::models::connection::ConnectionConfig;

const KAFKA_WATERMARK_CONCURRENCY: usize = 4;

#[derive(Clone)]
pub struct KafkaConnection {
    pub admin: Arc<AdminClient<DefaultClientContext>>,
    pub producer: Arc<FutureProducer>,
    pub config: ConnectionConfig,
    pub bootstrap_servers: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaTopicInfo {
    pub name: String,
    pub partitions: i32,
    pub internal: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaPartitionInfo {
    pub partition: i32,
    pub leader: i32,
    pub replicas: Vec<i32>,
    pub isr: Vec<i32>,
    pub low_watermark: i64,
    pub high_watermark: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaTopicMetadata {
    pub name: String,
    pub partitions: Vec<KafkaPartitionInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaTopicConfigEntry {
    pub name: String,
    pub value: Option<String>,
    pub source: String,
    pub is_read_only: bool,
    pub is_default: bool,
    pub is_sensitive: bool,
}

/// Shared config entry shape for topic/broker describe_configs.
pub type KafkaConfigEntry = KafkaTopicConfigEntry;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaBrokerInfo {
    pub id: i32,
    pub host: String,
    pub port: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaUnderReplicatedPartition {
    pub topic: String,
    pub partition: i32,
    pub leader: i32,
    pub replicas: Vec<i32>,
    pub isr: Vec<i32>,
    pub replica_count: i32,
    pub isr_count: i32,
    pub offline: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaClusterHealth {
    pub brokers: Vec<KafkaBrokerInfo>,
    pub topic_count: i32,
    pub internal_topic_count: i32,
    pub partition_count: i32,
    pub under_replicated_count: i32,
    pub offline_partition_count: i32,
    /// Up to max_entries under-replicated / offline partitions for UI.
    pub under_replicated: Vec<KafkaUnderReplicatedPartition>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaClusterHealthOptions {
    /// Max under-replicated/offline partition rows to return. Default 200.
    pub max_entries: Option<i32>,
    /// When true, include internal topics (starts with `__`). Default false.
    pub include_internal: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaAclBinding {
    pub resource_type: String,
    pub resource_name: String,
    pub pattern_type: String,
    pub principal: String,
    pub host: String,
    pub operation: String,
    pub permission_type: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaDescribeAclsRequest {
    /// Optional resource type filter: any|topic|group|broker|transactional_id. Default any.
    pub resource_type: Option<String>,
    /// Optional resource name filter. Empty/None means any.
    pub resource_name: Option<String>,
    /// Optional principal filter.
    pub principal: Option<String>,
    /// Optional host filter.
    pub host: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct KafkaPartitionSeed {
    partition: i32,
    leader: i32,
    replicas: Vec<i32>,
    isr: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaHeader {
    pub key: String,
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_encoding: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaMessage {
    pub topic: String,
    pub partition: i32,
    pub offset: i64,
    pub timestamp: Option<i64>,
    pub key: Option<String>,
    pub key_encoding: Option<String>,
    pub payload: Option<String>,
    pub payload_encoding: Option<String>,
    pub headers: Vec<KafkaHeader>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KafkaConsumeStartMode {
    Earliest,
    Latest,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaConsumeOptions {
    pub topic: String,
    pub partition: Option<i32>,
    pub offset: Option<i64>,
    pub start_mode: Option<KafkaConsumeStartMode>,
    pub limit: Option<usize>,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaProduceRequest {
    pub topic: String,
    pub key: Option<String>,
    pub payload: String,
    pub partition: Option<i32>,
    pub headers: Vec<KafkaHeader>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaProduceResult {
    pub topic: String,
    pub partition: i32,
    pub offset: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaCreateTopicRequest {
    pub topic: String,
    pub partitions: i32,
    pub replication_factor: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaConsumerGroupInfo {
    pub group_id: String,
    pub state: String,
    pub protocol: String,
    pub protocol_type: String,
    pub member_count: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaConsumerGroupLagQuery {
    /// Required. Lag is computed against this topic's partitions.
    pub topic: String,
    /// Optional. When set, only this consumer group is inspected.
    pub group_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaPartitionLag {
    pub topic: String,
    pub partition: i32,
    pub committed_offset: Option<i64>,
    pub low_watermark: i64,
    pub high_watermark: i64,
    /// Present only when a committed offset exists. lag = max(0, high_watermark - committed_offset).
    pub lag: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaConsumerGroupLag {
    pub group_id: String,
    pub state: String,
    pub protocol: String,
    pub protocol_type: String,
    pub member_count: i32,
    /// Sum of known partition lags only. Partitions without a committed offset are excluded.
    pub total_lag: i64,
    pub known_partition_count: i32,
    pub unknown_partition_count: i32,
    pub partitions: Vec<KafkaPartitionLag>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaReplayRequest {
    pub source_topic: String,
    pub target_topic: String,
    pub partition: Option<i32>,
    pub offset: Option<i64>,
    pub start_mode: Option<KafkaConsumeStartMode>,
    pub limit: Option<usize>,
    pub timeout_ms: Option<u64>,
    /// When true, each message is produced to the same partition id as the source message.
    pub preserve_partition: bool,
    pub target_partition: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaReplayResult {
    pub source_topic: String,
    pub target_topic: String,
    pub requested: usize,
    pub sent: usize,
    pub results: Vec<KafkaProduceResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KafkaOffsetResetMode {
    Earliest,
    Latest,
    /// Absolute offset for each selected partition.
    Offset,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaOffsetResetRequest {
    pub group_id: String,
    pub topic: String,
    /// When empty/None, all topic partitions are reset.
    pub partitions: Option<Vec<i32>>,
    pub mode: KafkaOffsetResetMode,
    /// Required when mode is Offset.
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaOffsetResetPartitionResult {
    pub partition: i32,
    pub previous_offset: Option<i64>,
    pub new_offset: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KafkaOffsetResetResult {
    pub group_id: String,
    pub topic: String,
    pub mode: String,
    pub partitions: Vec<KafkaOffsetResetPartitionResult>,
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
            return Some(value.to_string());
        }
    }
    None
}

pub fn kafka_bootstrap_servers(config: &ConnectionConfig, host: &str, port: u16) -> String {
    url_param(config, &["bootstrap.servers", "bootstrap_servers", "bootstrapServers"])
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| format!("{host}:{port}"))
}

pub fn kafka_client_config(config: &ConnectionConfig, host: &str, port: u16) -> Result<ClientConfig, String> {
    let mut client_config = ClientConfig::new();
    client_config.set("bootstrap.servers", kafka_bootstrap_servers(config, host, port));
    client_config.set(
        "client.id",
        url_param(config, &["client.id", "client_id", "clientId"]).unwrap_or_else(|| "dbx".to_string()),
    );
    client_config.set("socket.timeout.ms", (config.effective_connect_timeout_secs() * 1000).to_string());
    let message_timeout_secs =
        if config.effective_query_timeout_secs() == 0 { 30 } else { config.effective_query_timeout_secs() };
    client_config.set("message.timeout.ms", (message_timeout_secs * 1000).to_string());

    let security_protocol = url_param(config, &["security.protocol", "security_protocol", "securityProtocol"])
        .unwrap_or_else(|| {
            if config.ssl {
                "ssl".to_string()
            } else if !config.username.is_empty() {
                "sasl_plaintext".to_string()
            } else {
                "plaintext".to_string()
            }
        });
    client_config.set("security.protocol", security_protocol);

    if !config.ca_cert_path.trim().is_empty() {
        client_config.set("ssl.ca.location", config.ca_cert_path.trim());
    }

    if !config.username.is_empty() {
        client_config.set("sasl.username", config.username.as_str());
        client_config.set("sasl.password", config.password.as_str());
        client_config.set(
            "sasl.mechanism",
            url_param(config, &["sasl.mechanism", "sasl_mechanism", "saslMechanism"])
                .unwrap_or_else(|| "PLAIN".to_string()),
        );
    }

    if let Some(group_id) = url_param(config, &["group.id", "group_id", "groupId"]) {
        client_config.set("group.id", group_id);
    }

    Ok(client_config)
}

pub async fn connect(config: &ConnectionConfig, host: &str, port: u16) -> Result<KafkaConnection, String> {
    let client_config = kafka_client_config(config, host, port)?;
    let admin: AdminClient<DefaultClientContext> = client_config.create().map_err(|e| e.to_string())?;
    let producer: FutureProducer = client_config.create().map_err(|e| e.to_string())?;
    let bootstrap_servers = kafka_bootstrap_servers(config, host, port);
    Ok(KafkaConnection {
        admin: Arc::new(admin),
        producer: Arc::new(producer),
        config: config.clone(),
        bootstrap_servers,
    })
}

pub async fn test_connection(connection: &KafkaConnection, timeout: Duration) -> Result<(), String> {
    broker_count(connection, timeout).await.map(|_| ())
}

pub async fn broker_count(connection: &KafkaConnection, timeout: Duration) -> Result<usize, String> {
    let admin = connection.admin.clone();
    let broker_count = tokio::task::spawn_blocking(move || {
        let metadata = admin.inner().fetch_metadata(None, timeout).map_err(|e| e.to_string())?;
        Ok::<usize, String>(metadata.brokers().len())
    })
    .await
    .map_err(|error| error.to_string())??;
    if broker_count == 0 {
        return Err("Kafka metadata did not return any broker".to_string());
    }
    Ok(broker_count)
}

pub async fn list_topics(connection: &KafkaConnection) -> Result<Vec<KafkaTopicInfo>, String> {
    let timeout = Duration::from_secs(connection.config.effective_connect_timeout_secs().max(1));
    let admin = connection.admin.clone();
    let mut topics = tokio::task::spawn_blocking(move || {
        let metadata = admin.inner().fetch_metadata(None, timeout).map_err(|e| e.to_string())?;
        Ok::<Vec<KafkaTopicInfo>, String>(
            metadata
                .topics()
                .iter()
                .map(|topic| KafkaTopicInfo {
                    name: topic.name().to_string(),
                    partitions: topic.partitions().len() as i32,
                    internal: topic.name().starts_with("__"),
                })
                .collect(),
        )
    })
    .await
    .map_err(|error| error.to_string())??;
    topics.sort_by(|left, right| {
        left.name.to_lowercase().cmp(&right.name.to_lowercase()).then(left.name.cmp(&right.name))
    });
    Ok(topics)
}

pub async fn topic_configs(connection: &KafkaConnection, topic: &str) -> Result<Vec<KafkaTopicConfigEntry>, String> {
    ensure_topic_name(topic)?;
    let timeout = Duration::from_secs(connection.config.effective_connect_timeout_secs().max(1));
    let topic_owned = topic.to_string();
    let resource = ResourceSpecifier::Topic(topic_owned.as_str());
    let opts = AdminOptions::new().request_timeout(Some(timeout));
    let results = connection
        .admin
        .describe_configs([&resource], &opts)
        .await
        .map_err(|error| format!("Kafka describe_configs failed: {error}"))?;
    let first = results
        .into_iter()
        .next()
        .ok_or_else(|| format!("Kafka describe_configs returned empty result for topic '{topic}'"))?;
    let config = first.map_err(|code| format!("Kafka describe_configs failed for topic '{topic}': {code}"))?;
    let mut entries = config
        .entries
        .into_iter()
        .map(|entry| KafkaTopicConfigEntry {
            name: entry.name,
            value: if entry.is_sensitive { None } else { entry.value },
            source: format!("{:?}", entry.source),
            is_read_only: entry.is_read_only,
            is_default: entry.is_default,
            is_sensitive: entry.is_sensitive,
        })
        .collect::<Vec<_>>();
    entries.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(entries)
}

pub async fn list_brokers(connection: &KafkaConnection) -> Result<Vec<KafkaBrokerInfo>, String> {
    let timeout = Duration::from_secs(connection.config.effective_connect_timeout_secs().max(1));
    let admin = connection.admin.clone();
    tokio::task::spawn_blocking(move || {
        let metadata = admin
            .inner()
            .fetch_metadata(None, timeout)
            .map_err(|error| format!("Kafka fetch metadata failed: {error}"))?;
        let mut brokers = metadata
            .brokers()
            .iter()
            .map(|broker| KafkaBrokerInfo { id: broker.id(), host: broker.host().to_string(), port: broker.port() })
            .collect::<Vec<_>>();
        brokers.sort_by_key(|broker| broker.id);
        Ok::<Vec<KafkaBrokerInfo>, String>(brokers)
    })
    .await
    .map_err(|error| error.to_string())?
}

pub async fn broker_configs(connection: &KafkaConnection, broker_id: i32) -> Result<Vec<KafkaConfigEntry>, String> {
    let timeout = Duration::from_secs(connection.config.effective_connect_timeout_secs().max(1));
    let resource = ResourceSpecifier::Broker(broker_id);
    let opts = AdminOptions::new().request_timeout(Some(timeout));
    let results = connection
        .admin
        .describe_configs([&resource], &opts)
        .await
        .map_err(|error| format!("Kafka describe_configs(broker {broker_id}) failed: {error}"))?;
    let first = results
        .into_iter()
        .next()
        .ok_or_else(|| format!("Kafka describe_configs returned empty result for broker {broker_id}"))?;
    let config = first.map_err(|code| format!("Kafka describe_configs failed for broker {broker_id}: {code}"))?;
    let mut entries = config
        .entries
        .into_iter()
        .map(|entry| KafkaConfigEntry {
            name: entry.name,
            value: if entry.is_sensitive { None } else { entry.value },
            source: format!("{:?}", entry.source),
            is_read_only: entry.is_read_only,
            is_default: entry.is_default,
            is_sensitive: entry.is_sensitive,
        })
        .collect::<Vec<_>>();
    entries.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(entries)
}

pub async fn cluster_health(
    connection: &KafkaConnection,
    options: KafkaClusterHealthOptions,
) -> Result<KafkaClusterHealth, String> {
    let timeout = Duration::from_secs(connection.config.effective_connect_timeout_secs().max(1));
    let max_entries = options.max_entries.unwrap_or(200).clamp(1, 5000) as usize;
    let include_internal = options.include_internal.unwrap_or(false);
    let admin = connection.admin.clone();
    tokio::task::spawn_blocking(move || {
        let metadata = admin
            .inner()
            .fetch_metadata(None, timeout)
            .map_err(|error| format!("Kafka fetch metadata failed: {error}"))?;
        let mut brokers = metadata
            .brokers()
            .iter()
            .map(|broker| KafkaBrokerInfo { id: broker.id(), host: broker.host().to_string(), port: broker.port() })
            .collect::<Vec<_>>();
        brokers.sort_by_key(|broker| broker.id);

        let mut topic_count = 0i32;
        let mut internal_topic_count = 0i32;
        let mut partition_count = 0i32;
        let mut under_replicated_count = 0i32;
        let mut offline_partition_count = 0i32;
        let mut under_replicated = Vec::new();
        let mut truncated = false;

        for topic in metadata.topics() {
            let name = topic.name();
            let internal = name.starts_with("__");
            if internal {
                internal_topic_count += 1;
                if !include_internal {
                    continue;
                }
            }
            topic_count += 1;
            for partition in topic.partitions() {
                partition_count += 1;
                let replicas = partition.replicas().to_vec();
                let isr = partition.isr().to_vec();
                let leader = partition.leader();
                let offline = leader < 0;
                let under = isr.len() < replicas.len() || offline;
                if offline {
                    offline_partition_count += 1;
                }
                if under {
                    under_replicated_count += 1;
                    if under_replicated.len() < max_entries {
                        under_replicated.push(KafkaUnderReplicatedPartition {
                            topic: name.to_string(),
                            partition: partition.id(),
                            leader,
                            replica_count: replicas.len() as i32,
                            isr_count: isr.len() as i32,
                            replicas,
                            isr,
                            offline,
                        });
                    } else {
                        truncated = true;
                    }
                }
            }
        }

        under_replicated.sort_by(|left, right| {
            right
                .offline
                .cmp(&left.offline)
                .then(left.topic.cmp(&right.topic))
                .then(left.partition.cmp(&right.partition))
        });

        Ok(KafkaClusterHealth {
            brokers,
            topic_count,
            internal_topic_count,
            partition_count,
            under_replicated_count,
            offline_partition_count,
            under_replicated,
            truncated,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

pub async fn describe_acls(
    connection: &KafkaConnection,
    request: KafkaDescribeAclsRequest,
) -> Result<Vec<KafkaAclBinding>, String> {
    let timeout = Duration::from_secs(connection.config.effective_connect_timeout_secs().max(1));
    let admin = connection.admin.clone();
    tokio::task::spawn_blocking(move || describe_acls_blocking(&admin, &request, timeout))
        .await
        .map_err(|error| error.to_string())?
}

fn describe_acls_blocking(
    admin: &AdminClient<DefaultClientContext>,
    request: &KafkaDescribeAclsRequest,
    timeout: Duration,
) -> Result<Vec<KafkaAclBinding>, String> {
    use rdkafka::bindings;
    use std::ffi::CStr;
    use std::os::raw::c_char;
    use std::ptr;
    use std::time::Instant;

    let resource_type = parse_acl_resource_type(request.resource_type.as_deref())?;
    let pattern_type = bindings::rd_kafka_ResourcePatternType_t::RD_KAFKA_RESOURCE_PATTERN_ANY;
    let operation = bindings::rd_kafka_AclOperation_t::RD_KAFKA_ACL_OPERATION_ANY;
    let permission = bindings::rd_kafka_AclPermissionType_t::RD_KAFKA_ACL_PERMISSION_TYPE_ANY;

    let name_c = optional_cstring(request.resource_name.as_deref())?;
    let principal_c = optional_cstring(request.principal.as_deref())?;
    let host_c = optional_cstring(request.host.as_deref())?;

    unsafe {
        let rk = admin.inner().native_ptr();
        if rk.is_null() {
            return Err("Kafka native client pointer is null".to_string());
        }
        let queue = bindings::rd_kafka_queue_new(rk);
        if queue.is_null() {
            return Err("Kafka admin queue create failed".to_string());
        }

        let mut errbuf = vec![0 as c_char; 512];
        let opts =
            bindings::rd_kafka_AdminOptions_new(rk, bindings::rd_kafka_admin_op_t::RD_KAFKA_ADMIN_OP_DESCRIBEACLS);
        if opts.is_null() {
            bindings::rd_kafka_queue_destroy(queue);
            return Err("Kafka AdminOptions create failed for DescribeAcls".to_string());
        }
        let timeout_ms = timeout.as_millis().min(i32::MAX as u128) as i32;
        let set_timeout =
            bindings::rd_kafka_AdminOptions_set_request_timeout(opts, timeout_ms, errbuf.as_mut_ptr(), errbuf.len());
        if set_timeout != bindings::rd_kafka_resp_err_t::RD_KAFKA_RESP_ERR_NO_ERROR {
            let msg = cstr_from_buf(&errbuf);
            bindings::rd_kafka_AdminOptions_destroy(opts);
            bindings::rd_kafka_queue_destroy(queue);
            return Err(format!("Kafka AdminOptions set timeout failed: {msg}"));
        }

        let filter = bindings::rd_kafka_AclBindingFilter_new(
            resource_type,
            name_c.as_ref().map(|v: &std::ffi::CString| v.as_ptr()).unwrap_or(ptr::null()),
            pattern_type,
            principal_c.as_ref().map(|v: &std::ffi::CString| v.as_ptr()).unwrap_or(ptr::null()),
            host_c.as_ref().map(|v: &std::ffi::CString| v.as_ptr()).unwrap_or(ptr::null()),
            operation,
            permission,
            errbuf.as_mut_ptr(),
            errbuf.len(),
        );
        if filter.is_null() {
            let msg = cstr_from_buf(&errbuf);
            bindings::rd_kafka_AdminOptions_destroy(opts);
            bindings::rd_kafka_queue_destroy(queue);
            return Err(format!("Kafka AclBindingFilter create failed: {msg}"));
        }

        bindings::rd_kafka_DescribeAcls(rk, filter, opts, queue);
        bindings::rd_kafka_AclBinding_destroy(filter);
        bindings::rd_kafka_AdminOptions_destroy(opts);

        let deadline = Instant::now() + timeout + Duration::from_secs(1);
        let result = loop {
            if Instant::now() > deadline {
                bindings::rd_kafka_queue_destroy(queue);
                return Err("Kafka DescribeAcls timed out".to_string());
            }
            let event = bindings::rd_kafka_queue_poll(queue, 200);
            if event.is_null() {
                continue;
            }
            let event_type = bindings::rd_kafka_event_type(event);
            if event_type != bindings::RD_KAFKA_EVENT_DESCRIBEACLS_RESULT {
                let err = bindings::rd_kafka_event_error(event);
                if err != bindings::rd_kafka_resp_err_t::RD_KAFKA_RESP_ERR_NO_ERROR {
                    let msg =
                        CStr::from_ptr(bindings::rd_kafka_event_error_string(event)).to_string_lossy().into_owned();
                    bindings::rd_kafka_event_destroy(event);
                    bindings::rd_kafka_queue_destroy(queue);
                    return Err(format!("Kafka DescribeAcls failed: {msg}"));
                }
                bindings::rd_kafka_event_destroy(event);
                continue;
            }
            let err = bindings::rd_kafka_event_error(event);
            if err != bindings::rd_kafka_resp_err_t::RD_KAFKA_RESP_ERR_NO_ERROR {
                let msg = CStr::from_ptr(bindings::rd_kafka_event_error_string(event)).to_string_lossy().into_owned();
                bindings::rd_kafka_event_destroy(event);
                bindings::rd_kafka_queue_destroy(queue);
                return Err(format!("Kafka DescribeAcls failed: {msg}"));
            }
            let result_ptr = bindings::rd_kafka_event_DescribeAcls_result(event);
            if result_ptr.is_null() {
                bindings::rd_kafka_event_destroy(event);
                bindings::rd_kafka_queue_destroy(queue);
                return Err("Kafka DescribeAcls returned null result".to_string());
            }
            let mut count: usize = 0;
            let acls_ptr = bindings::rd_kafka_DescribeAcls_result_acls(result_ptr, &mut count);
            let mut out = Vec::with_capacity(count);
            if !acls_ptr.is_null() {
                for index in 0..count {
                    let acl = *acls_ptr.add(index);
                    if acl.is_null() {
                        continue;
                    }
                    out.push(KafkaAclBinding {
                        resource_type: acl_resource_type_name(bindings::rd_kafka_AclBinding_restype(acl)),
                        resource_name: cstr_or_empty(bindings::rd_kafka_AclBinding_name(acl)),
                        pattern_type: acl_pattern_type_name(bindings::rd_kafka_AclBinding_resource_pattern_type(acl)),
                        principal: cstr_or_empty(bindings::rd_kafka_AclBinding_principal(acl)),
                        host: cstr_or_empty(bindings::rd_kafka_AclBinding_host(acl)),
                        operation: acl_operation_name(bindings::rd_kafka_AclBinding_operation(acl)),
                        permission_type: acl_permission_name(bindings::rd_kafka_AclBinding_permission_type(acl)),
                    });
                }
            }
            bindings::rd_kafka_event_destroy(event);
            bindings::rd_kafka_queue_destroy(queue);
            out.sort_by(|left, right| {
                left.resource_type
                    .cmp(&right.resource_type)
                    .then(left.resource_name.cmp(&right.resource_name))
                    .then(left.principal.cmp(&right.principal))
                    .then(left.operation.cmp(&right.operation))
            });
            break out;
        };
        Ok(result)
    }
}

fn optional_cstring(value: Option<&str>) -> Result<Option<std::ffi::CString>, String> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        Some(value) => std::ffi::CString::new(value).map(Some).map_err(|error| format!("Invalid CString: {error}")),
        None => Ok(None),
    }
}

fn cstr_from_buf(buf: &[std::os::raw::c_char]) -> String {
    use std::ffi::CStr;
    let bytes = buf.iter().map(|b| *b as u8).collect::<Vec<_>>();
    match CStr::from_bytes_until_nul(&bytes) {
        Ok(value) => value.to_string_lossy().into_owned(),
        Err(_) => String::new(),
    }
}

fn cstr_or_empty(ptr: *const std::os::raw::c_char) -> String {
    use std::ffi::CStr;
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() }
}

fn parse_acl_resource_type(value: Option<&str>) -> Result<rdkafka::bindings::rd_kafka_ResourceType_t, String> {
    use rdkafka::bindings::rd_kafka_ResourceType_t::*;
    match value.map(str::trim).filter(|v| !v.is_empty()).unwrap_or("any").to_ascii_lowercase().as_str() {
        "any" | "*" => Ok(RD_KAFKA_RESOURCE_ANY),
        "topic" => Ok(RD_KAFKA_RESOURCE_TOPIC),
        "group" => Ok(RD_KAFKA_RESOURCE_GROUP),
        "broker" | "cluster" => Ok(RD_KAFKA_RESOURCE_BROKER),
        "transactional_id" | "transactional-id" => Ok(RD_KAFKA_RESOURCE_TRANSACTIONAL_ID),
        other => Err(format!("Unsupported ACL resource_type '{other}' (use any|topic|group|broker|transactional_id)")),
    }
}

fn acl_resource_type_name(value: rdkafka::bindings::rd_kafka_ResourceType_t) -> String {
    use rdkafka::bindings::rd_kafka_ResourceType_t::*;
    match value {
        RD_KAFKA_RESOURCE_ANY => "any".to_string(),
        RD_KAFKA_RESOURCE_TOPIC => "topic".to_string(),
        RD_KAFKA_RESOURCE_GROUP => "group".to_string(),
        RD_KAFKA_RESOURCE_BROKER => "broker".to_string(),
        RD_KAFKA_RESOURCE_TRANSACTIONAL_ID => "transactional_id".to_string(),
        RD_KAFKA_RESOURCE_UNKNOWN => "unknown".to_string(),
        other => format!("resource({other:?})"),
    }
}

fn acl_pattern_type_name(value: rdkafka::bindings::rd_kafka_ResourcePatternType_t) -> String {
    use rdkafka::bindings::rd_kafka_ResourcePatternType_t::*;
    match value {
        RD_KAFKA_RESOURCE_PATTERN_ANY => "any".to_string(),
        RD_KAFKA_RESOURCE_PATTERN_MATCH => "match".to_string(),
        RD_KAFKA_RESOURCE_PATTERN_LITERAL => "literal".to_string(),
        RD_KAFKA_RESOURCE_PATTERN_PREFIXED => "prefixed".to_string(),
        RD_KAFKA_RESOURCE_PATTERN_UNKNOWN => "unknown".to_string(),
        other => format!("pattern({other:?})"),
    }
}

fn acl_operation_name(value: rdkafka::bindings::rd_kafka_AclOperation_t) -> String {
    use rdkafka::bindings::rd_kafka_AclOperation_t::*;
    match value {
        RD_KAFKA_ACL_OPERATION_ANY => "Any".to_string(),
        RD_KAFKA_ACL_OPERATION_ALL => "All".to_string(),
        RD_KAFKA_ACL_OPERATION_READ => "Read".to_string(),
        RD_KAFKA_ACL_OPERATION_WRITE => "Write".to_string(),
        RD_KAFKA_ACL_OPERATION_CREATE => "Create".to_string(),
        RD_KAFKA_ACL_OPERATION_DELETE => "Delete".to_string(),
        RD_KAFKA_ACL_OPERATION_ALTER => "Alter".to_string(),
        RD_KAFKA_ACL_OPERATION_DESCRIBE => "Describe".to_string(),
        RD_KAFKA_ACL_OPERATION_CLUSTER_ACTION => "ClusterAction".to_string(),
        RD_KAFKA_ACL_OPERATION_DESCRIBE_CONFIGS => "DescribeConfigs".to_string(),
        RD_KAFKA_ACL_OPERATION_ALTER_CONFIGS => "AlterConfigs".to_string(),
        RD_KAFKA_ACL_OPERATION_IDEMPOTENT_WRITE => "IdempotentWrite".to_string(),
        RD_KAFKA_ACL_OPERATION_UNKNOWN => "Unknown".to_string(),
        other => format!("Op({other:?})"),
    }
}

fn acl_permission_name(value: rdkafka::bindings::rd_kafka_AclPermissionType_t) -> String {
    use rdkafka::bindings::rd_kafka_AclPermissionType_t::*;
    match value {
        RD_KAFKA_ACL_PERMISSION_TYPE_ANY => "Any".to_string(),
        RD_KAFKA_ACL_PERMISSION_TYPE_DENY => "Deny".to_string(),
        RD_KAFKA_ACL_PERMISSION_TYPE_ALLOW => "Allow".to_string(),
        RD_KAFKA_ACL_PERMISSION_TYPE_UNKNOWN => "Unknown".to_string(),
        other => format!("Perm({other:?})"),
    }
}

pub async fn topic_metadata(connection: &KafkaConnection, topic: &str) -> Result<KafkaTopicMetadata, String> {
    ensure_topic_name(topic)?;
    let partition_seeds = topic_partition_seeds(connection, topic).await?;
    let partitions = partitions_with_watermarks(connection, topic, partition_seeds).await?;

    Ok(KafkaTopicMetadata { name: topic.to_string(), partitions })
}

async fn topic_partition_seeds(connection: &KafkaConnection, topic: &str) -> Result<Vec<KafkaPartitionSeed>, String> {
    let timeout = Duration::from_secs(connection.config.effective_connect_timeout_secs().max(1));
    let admin = connection.admin.clone();
    let topic = topic.to_string();
    tokio::task::spawn_blocking(move || {
        let metadata = admin.inner().fetch_metadata(Some(&topic), timeout).map_err(|e| e.to_string())?;
        let topic_metadata = metadata
            .topics()
            .iter()
            .find(|metadata_topic| metadata_topic.name() == topic)
            .ok_or_else(|| format!("Kafka topic not found: {topic}"))?;
        Ok::<Vec<KafkaPartitionSeed>, String>(
            topic_metadata
                .partitions()
                .iter()
                .map(|partition| KafkaPartitionSeed {
                    partition: partition.id(),
                    leader: partition.leader(),
                    replicas: partition.replicas().to_vec(),
                    isr: partition.isr().to_vec(),
                })
                .collect(),
        )
    })
    .await
    .map_err(|error| error.to_string())?
}

async fn partitions_with_watermarks(
    connection: &KafkaConnection,
    topic: &str,
    partition_seeds: Vec<KafkaPartitionSeed>,
) -> Result<Vec<KafkaPartitionInfo>, String> {
    let timeout = Duration::from_secs(connection.config.effective_connect_timeout_secs().max(1));
    let mut partitions = stream::iter(partition_seeds.into_iter().map(|partition| {
        let admin = connection.admin.clone();
        let topic = topic.to_string();
        async move {
            let admin = admin.clone();
            let partition_id = partition.partition;
            let (low_watermark, high_watermark) =
                tokio::task::spawn_blocking(move || admin.inner().fetch_watermarks(&topic, partition_id, timeout))
                    .await
                    .map_err(|error| error.to_string())?
                    .map_err(|error| format!("Kafka partition {partition_id} watermark fetch failed: {error}"))?;
            Ok::<KafkaPartitionInfo, String>(KafkaPartitionInfo {
                partition: partition_id,
                leader: partition.leader,
                replicas: partition.replicas,
                isr: partition.isr,
                low_watermark,
                high_watermark,
            })
        }
    }))
    .buffer_unordered(KAFKA_WATERMARK_CONCURRENCY)
    .try_collect::<Vec<_>>()
    .await?;
    partitions.sort_by_key(|partition| partition.partition);
    Ok(partitions)
}

pub async fn create_topic(connection: &KafkaConnection, request: KafkaCreateTopicRequest) -> Result<(), String> {
    ensure_topic_name(&request.topic)?;
    if request.partitions <= 0 {
        return Err("Kafka topic partitions must be greater than 0".to_string());
    }
    if request.replication_factor <= 0 {
        return Err("Kafka topic replication factor must be greater than 0".to_string());
    }

    let new_topic =
        NewTopic::new(&request.topic, request.partitions, TopicReplication::Fixed(request.replication_factor));
    let results =
        connection.admin.create_topics(&[new_topic], &AdminOptions::new()).await.map_err(|e| e.to_string())?;
    topic_admin_result(results, &request.topic)
}

pub async fn delete_topic(connection: &KafkaConnection, topic: &str) -> Result<(), String> {
    ensure_topic_name(topic)?;
    let results = connection.admin.delete_topics(&[topic], &AdminOptions::new()).await.map_err(|e| e.to_string())?;
    topic_admin_result(results, topic)
}

pub async fn list_consumer_groups(connection: &KafkaConnection) -> Result<Vec<KafkaConsumerGroupInfo>, String> {
    let timeout = Duration::from_secs(connection.config.effective_connect_timeout_secs().max(1));
    let admin = connection.admin.clone();
    tokio::task::spawn_blocking(move || {
        let group_list = admin
            .inner()
            .fetch_group_list(None, timeout)
            .map_err(|error| format!("Kafka consumer group list failed: {error}"))?;
        let mut groups = group_list
            .groups()
            .iter()
            .map(|group| KafkaConsumerGroupInfo {
                group_id: group.name().to_string(),
                state: group.state().to_string(),
                protocol: group.protocol().to_string(),
                protocol_type: group.protocol_type().to_string(),
                member_count: group.members().len() as i32,
            })
            .collect::<Vec<_>>();
        groups.sort_by(|left, right| left.group_id.cmp(&right.group_id));
        Ok(groups)
    })
    .await
    .map_err(|error| error.to_string())?
}

pub async fn consumer_group_lags(
    connection: &KafkaConnection,
    query: KafkaConsumerGroupLagQuery,
) -> Result<Vec<KafkaConsumerGroupLag>, String> {
    ensure_topic_name(&query.topic)?;
    let topic = query.topic.trim().to_string();
    let group_filter = query.group_id.as_ref().map(|value| value.trim().to_string()).filter(|value| !value.is_empty());
    let include_groups_without_commits = group_filter.is_some();

    let groups = list_consumer_groups(connection).await?;
    let selected_groups = if let Some(group_id) = group_filter.as_ref() {
        let matched = groups.into_iter().filter(|group| group.group_id == *group_id).collect::<Vec<_>>();
        if matched.is_empty() {
            return Err(format!("Kafka consumer group not found: {group_id}"));
        }
        matched
    } else {
        groups
    };

    let partition_metadata = topic_metadata(connection, &topic).await?;
    if partition_metadata.partitions.is_empty() {
        return Ok(Vec::new());
    }

    let results = stream::iter(selected_groups.into_iter().map(|group| {
        let connection = connection.clone();
        let topic = topic.clone();
        let partitions = partition_metadata.partitions.clone();
        async move { consumer_group_topic_lag(&connection, group, &topic, &partitions).await }
    }))
    .buffer_unordered(4)
    .collect::<Vec<_>>()
    .await;

    let mut lags = Vec::new();
    let mut first_error: Option<String> = None;
    for item in results {
        match item {
            Ok(lag) => lags.push(lag),
            Err(err) => {
                if include_groups_without_commits {
                    return Err(err);
                }
                if first_error.is_none() {
                    first_error = Some(err);
                }
            }
        }
    }
    if lags.is_empty() {
        if let Some(err) = first_error {
            return Err(err);
        }
    }

    // When listing all groups for a topic, only keep groups that have committed offsets on this topic.
    // A specific group filter still returns the group even when every partition is unknown.
    if !include_groups_without_commits {
        lags.retain(|group| group.known_partition_count > 0);
    }
    lags.sort_by(|left, right| right.total_lag.cmp(&left.total_lag).then(left.group_id.cmp(&right.group_id)));
    Ok(lags)
}

async fn consumer_group_topic_lag(
    connection: &KafkaConnection,
    group: KafkaConsumerGroupInfo,
    topic: &str,
    partitions: &[KafkaPartitionInfo],
) -> Result<KafkaConsumerGroupLag, String> {
    let timeout = Duration::from_secs(connection.config.effective_connect_timeout_secs().max(1));
    let connection = connection.clone();
    let group_id = group.group_id.clone();
    let topic_owned = topic.to_string();
    let partition_ids = partitions.iter().map(|partition| partition.partition).collect::<Vec<_>>();

    let committed = tokio::task::spawn_blocking(move || {
        fetch_group_committed_offsets(&connection, &group_id, &topic_owned, &partition_ids, timeout)
    })
    .await
    .map_err(|error| error.to_string())??;

    let partition_lags = build_partition_lags(topic, partitions, &committed);
    let known_partition_count = partition_lags.iter().filter(|item| item.lag.is_some()).count() as i32;
    let unknown_partition_count = partition_lags.len() as i32 - known_partition_count;
    let total_lag = partition_lags.iter().filter_map(|item| item.lag).sum::<i64>();

    Ok(KafkaConsumerGroupLag {
        group_id: group.group_id,
        state: group.state,
        protocol: group.protocol,
        protocol_type: group.protocol_type,
        member_count: group.member_count,
        total_lag,
        known_partition_count,
        unknown_partition_count,
        partitions: partition_lags,
    })
}

fn fetch_group_committed_offsets(
    connection: &KafkaConnection,
    group_id: &str,
    topic: &str,
    partitions: &[i32],
    timeout: Duration,
) -> Result<Vec<(i32, Option<i64>)>, String> {
    let mut client_config = kafka_client_config(&connection.config, &connection.bootstrap_servers, 0)?;
    client_config.set("bootstrap.servers", connection.bootstrap_servers.as_str());
    client_config.set("group.id", group_id);
    client_config.set("enable.auto.commit", "false");
    client_config.set("enable.auto.offset.store", "false");
    client_config.set("allow.auto.create.topics", "false");

    let consumer: BaseConsumer =
        client_config.create().map_err(|error| format!("Kafka consumer create failed: {error}"))?;
    let mut tpl = TopicPartitionList::with_capacity(partitions.len());
    for partition in partitions {
        tpl.add_partition_offset(topic, *partition, Offset::Invalid)
            .map_err(|error| format!("Kafka TPL build failed for {topic}[{partition}]: {error}"))?;
    }

    let committed = consumer
        .committed_offsets(tpl, timeout)
        .map_err(|error| format!("Kafka committed offsets failed for group {group_id}: {error}"))?;

    let mut offsets = committed
        .elements_for_topic(topic)
        .into_iter()
        .map(|element| (element.partition(), committed_offset_value(element.offset())))
        .collect::<Vec<_>>();
    offsets.sort_by_key(|(partition, _)| *partition);
    Ok(offsets)
}

fn committed_offset_value(offset: Offset) -> Option<i64> {
    match offset {
        Offset::Offset(value) if value >= 0 => Some(value),
        _ => None,
    }
}

fn build_partition_lags(
    topic: &str,
    partitions: &[KafkaPartitionInfo],
    committed: &[(i32, Option<i64>)],
) -> Vec<KafkaPartitionLag> {
    let committed_map = committed.iter().copied().collect::<std::collections::BTreeMap<_, _>>();
    partitions
        .iter()
        .map(|partition| {
            let committed_offset = committed_map.get(&partition.partition).copied().flatten();
            KafkaPartitionLag {
                topic: topic.to_string(),
                partition: partition.partition,
                committed_offset,
                low_watermark: partition.low_watermark,
                high_watermark: partition.high_watermark,
                lag: compute_partition_lag(committed_offset, partition.high_watermark),
            }
        })
        .collect()
}

fn compute_partition_lag(committed_offset: Option<i64>, high_watermark: i64) -> Option<i64> {
    committed_offset.map(|committed| high_watermark.saturating_sub(committed).max(0))
}

pub async fn reset_consumer_offsets(
    connection: &KafkaConnection,
    request: KafkaOffsetResetRequest,
) -> Result<KafkaOffsetResetResult, String> {
    let group_id = request.group_id.trim();
    if group_id.is_empty() {
        return Err("Kafka consumer group id is required".to_string());
    }
    ensure_topic_name(&request.topic)?;

    let groups = list_consumer_groups(connection).await?;
    if let Some(group) = groups.iter().find(|group| group.group_id == group_id) {
        if group.member_count > 0 {
            return Err(format!(
                "Kafka consumer group '{group_id}' is active with {} member(s) (state={}); stop consumers before resetting offsets",
                group.member_count, group.state
            ));
        }
    }

    let metadata = topic_metadata(connection, &request.topic).await?;
    if metadata.partitions.is_empty() {
        return Err(format!("Kafka topic has no partitions: {}", request.topic));
    }

    let selected: Vec<&KafkaPartitionInfo> = match request.partitions.as_ref() {
        Some(parts) if !parts.is_empty() => {
            let mut selected = Vec::new();
            for partition in parts {
                let found = metadata
                    .partitions
                    .iter()
                    .find(|item| item.partition == *partition)
                    .ok_or_else(|| format!("Kafka partition {} not found on topic {}", partition, request.topic))?;
                selected.push(found);
            }
            selected
        }
        _ => metadata.partitions.iter().collect(),
    };

    let mode_label = match request.mode {
        KafkaOffsetResetMode::Earliest => "earliest",
        KafkaOffsetResetMode::Latest => "latest",
        KafkaOffsetResetMode::Offset => "offset",
    };

    let absolute_offsets: Vec<(i32, i64)> = match request.mode {
        KafkaOffsetResetMode::Earliest => selected.iter().map(|part| (part.partition, part.low_watermark)).collect(),
        KafkaOffsetResetMode::Latest => selected.iter().map(|part| (part.partition, part.high_watermark)).collect(),
        KafkaOffsetResetMode::Offset => {
            let offset = request.offset.ok_or_else(|| "Kafka offset is required when mode is offset".to_string())?;
            if offset < 0 {
                return Err("Kafka offset must be >= 0".to_string());
            }
            selected.iter().map(|part| (part.partition, offset)).collect()
        }
    };

    let partition_ids = absolute_offsets.iter().map(|(partition, _)| *partition).collect::<Vec<_>>();
    let previous =
        fetch_group_committed_offsets(connection, group_id, &request.topic, &partition_ids, Duration::from_secs(10))?;
    let previous_map = previous.into_iter().collect::<std::collections::BTreeMap<_, _>>();

    let mut client_config = kafka_client_config(&connection.config, &connection.bootstrap_servers, 0)?;
    client_config.set("bootstrap.servers", connection.bootstrap_servers.as_str());
    client_config.set("group.id", group_id);
    client_config.set("enable.auto.commit", "false");
    client_config.set("enable.auto.offset.store", "false");
    client_config.set("allow.auto.create.topics", "false");

    let consumer: BaseConsumer =
        client_config.create().map_err(|error| format!("Kafka consumer create failed: {error}"))?;

    let mut tpl = TopicPartitionList::with_capacity(absolute_offsets.len());
    for (partition, offset) in &absolute_offsets {
        tpl.add_partition_offset(&request.topic, *partition, Offset::Offset(*offset))
            .map_err(|error| format!("Kafka TPL build failed for {}[{partition}]: {error}", request.topic))?;
    }

    consumer
        .commit(&tpl, rdkafka::consumer::CommitMode::Sync)
        .map_err(|error| format!("Kafka offset reset commit failed for group {group_id}: {error}"))?;

    Ok(KafkaOffsetResetResult {
        group_id: group_id.to_string(),
        topic: request.topic,
        mode: mode_label.to_string(),
        partitions: absolute_offsets
            .into_iter()
            .map(|(partition, new_offset)| KafkaOffsetResetPartitionResult {
                partition,
                previous_offset: previous_map.get(&partition).copied().flatten(),
                new_offset,
            })
            .collect(),
    })
}
pub async fn consume_preview(
    connection: &KafkaConnection,
    options: KafkaConsumeOptions,
) -> Result<Vec<KafkaMessage>, String> {
    ensure_topic_name(&options.topic)?;
    let limit = options.limit.unwrap_or(50).clamp(1, 500);
    let timeout = Duration::from_millis(options.timeout_ms.unwrap_or(1000).clamp(100, 30_000));
    let start_mode = effective_consume_start_mode(&options);
    let mut client_config = kafka_client_config(&connection.config, &connection.bootstrap_servers, 0)?;
    client_config.set("bootstrap.servers", connection.bootstrap_servers.as_str());
    client_config.set("group.id", format!("dbx-preview-{}", uuid::Uuid::new_v4()));
    client_config.set("enable.auto.commit", "false");
    client_config.set("auto.offset.reset", "earliest");

    let consumer: BaseConsumer = client_config.create().map_err(|e| e.to_string())?;
    let partition_seeds = topic_partition_seeds(connection, &options.topic).await?;
    let target_partition_seeds = target_partition_seeds(&options.topic, partition_seeds, options.partition)?;
    if target_partition_seeds.is_empty() {
        return Ok(Vec::new());
    }
    let partition_metadata = partitions_with_watermarks(connection, &options.topic, target_partition_seeds).await?;

    let deadline = std::time::Instant::now() + timeout;
    let mut messages = Vec::new();
    let mut assignment = TopicPartitionList::new();
    for partition_metadata in partition_metadata {
        let partition_offset = preview_start_offset(
            start_mode,
            options.offset,
            partition_metadata.low_watermark,
            partition_metadata.high_watermark,
            limit,
        );
        assignment
            .add_partition_offset(&options.topic, partition_metadata.partition, Offset::Offset(partition_offset))
            .map_err(|e| e.to_string())?;
    }
    consumer.assign(&assignment).map_err(|e| e.to_string())?;

    while messages.len() < limit && std::time::Instant::now() < deadline {
        match consumer.poll(Duration::from_millis(100)) {
            Some(Ok(message)) => messages.push(kafka_message_to_view(&message)),
            Some(Err(error)) => return Err(error.to_string()),
            None => {}
        }
    }

    sort_preview_messages(&mut messages, start_mode);
    messages.truncate(limit);
    Ok(messages)
}

pub async fn produce_message(
    connection: &KafkaConnection,
    request: KafkaProduceRequest,
) -> Result<KafkaProduceResult, String> {
    ensure_topic_name(&request.topic)?;
    let mut headers = OwnedHeaders::new();
    for header in &request.headers {
        if header.key.trim().is_empty() {
            return Err("Kafka header key cannot be empty".to_string());
        }
        headers = headers.insert(rdkafka::message::Header {
            key: header.key.as_str(),
            value: header.value.as_deref().map(str::as_bytes),
        });
    }

    let mut record = FutureRecord::to(&request.topic).payload(&request.payload).headers(headers);
    if let Some(key) = request.key.as_deref() {
        record = record.key(key);
    }
    if let Some(partition) = request.partition {
        record = record.partition(partition);
    }

    let timeout_secs = if connection.config.effective_query_timeout_secs() == 0 {
        30
    } else {
        connection.config.effective_query_timeout_secs()
    };
    let timeout = Duration::from_secs(timeout_secs);
    match connection.producer.send(record, timeout).await {
        Ok((partition, offset)) => Ok(KafkaProduceResult { topic: request.topic, partition, offset }),
        Err((error, _)) => {
            let hint =
                if is_broker_unreachable_error(&error) { advertised_broker_hint(connection).await } else { None };
            Err(match hint {
                Some(hint) => format!("{error}. {hint}"),
                None => error.to_string(),
            })
        }
    }
}

fn is_broker_unreachable_error(error: &rdkafka::error::KafkaError) -> bool {
    matches!(
        error.rdkafka_error_code(),
        Some(
            RDKafkaErrorCode::MessageTimedOut
                | RDKafkaErrorCode::BrokerTransportFailure
                | RDKafkaErrorCode::AllBrokersDown
                | RDKafkaErrorCode::Resolve
                | RDKafkaErrorCode::RequestTimedOut
        )
    )
}

/// Metadata is fetched through the bootstrap address, but produce/consume connect to the
/// partition leader's advertised address; surface those when they are likely unreachable.
async fn advertised_broker_hint(connection: &KafkaConnection) -> Option<String> {
    let brokers = list_brokers(connection).await.ok()?;
    if brokers.is_empty() {
        return None;
    }
    let advertised = brokers.iter().map(|broker| format!("{}:{}", broker.host, broker.port)).collect::<Vec<_>>();
    let bootstrap = connection.bootstrap_servers.to_ascii_lowercase();
    if advertised.iter().all(|address| bootstrap.contains(&address.to_ascii_lowercase())) {
        return None;
    }
    Some(format!(
        "Brokers advertise [{}] but bootstrap is [{}]; make sure this machine can reach the advertised addresses (check broker advertised.listeners, hosts file, or SSH tunnel/NAT)",
        advertised.join(", "),
        connection.bootstrap_servers
    ))
}

pub async fn replay_messages(
    connection: &KafkaConnection,
    request: KafkaReplayRequest,
) -> Result<KafkaReplayResult, String> {
    ensure_topic_name(&request.source_topic)?;
    ensure_topic_name(&request.target_topic)?;
    let limit = request.limit.unwrap_or(20).clamp(1, 100);
    let timeout = Duration::from_millis(request.timeout_ms.unwrap_or(3000).clamp(100, 30_000));
    let start_mode = effective_consume_start_mode(&KafkaConsumeOptions {
        topic: request.source_topic.clone(),
        partition: request.partition,
        offset: request.offset,
        start_mode: request.start_mode.clone(),
        limit: Some(limit),
        timeout_ms: request.timeout_ms,
    });

    let mut client_config = kafka_client_config(&connection.config, &connection.bootstrap_servers, 0)?;
    client_config.set("bootstrap.servers", connection.bootstrap_servers.as_str());
    client_config.set("group.id", format!("dbx-replay-{}", uuid::Uuid::new_v4()));
    client_config.set("enable.auto.commit", "false");
    client_config.set("auto.offset.reset", "earliest");

    let consumer: BaseConsumer =
        client_config.create().map_err(|e| format!("Kafka replay consumer create failed: {e}"))?;
    let partition_seeds = topic_partition_seeds(connection, &request.source_topic).await?;
    let target_partition_seeds = target_partition_seeds(&request.source_topic, partition_seeds, request.partition)?;
    if target_partition_seeds.is_empty() {
        return Ok(KafkaReplayResult {
            source_topic: request.source_topic,
            target_topic: request.target_topic,
            requested: limit,
            sent: 0,
            results: Vec::new(),
        });
    }
    let partition_metadata =
        partitions_with_watermarks(connection, &request.source_topic, target_partition_seeds).await?;

    let mut assignment = TopicPartitionList::new();
    for partition_metadata in &partition_metadata {
        let partition_offset = preview_start_offset(
            start_mode.clone(),
            request.offset,
            partition_metadata.low_watermark,
            partition_metadata.high_watermark,
            limit,
        );
        assignment
            .add_partition_offset(&request.source_topic, partition_metadata.partition, Offset::Offset(partition_offset))
            .map_err(|e| e.to_string())?;
    }
    consumer.assign(&assignment).map_err(|e| e.to_string())?;

    let deadline = std::time::Instant::now() + timeout;
    let mut raw_messages = Vec::new();
    while raw_messages.len() < limit && std::time::Instant::now() < deadline {
        match consumer.poll(Duration::from_millis(100)) {
            Some(Ok(message)) => {
                let headers = message
                    .headers()
                    .map(|headers| {
                        (0..headers.count())
                            .map(|idx| headers.get(idx))
                            .map(|header| (header.key.to_string(), header.value.map(|value| value.to_vec())))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                raw_messages.push((
                    message.partition(),
                    message.key().map(|value| value.to_vec()),
                    message.payload().map(|value| value.to_vec()).unwrap_or_default(),
                    headers,
                ));
            }
            Some(Err(error)) => return Err(error.to_string()),
            None => {}
        }
    }

    let mut results = Vec::with_capacity(raw_messages.len());
    for (source_partition, key, payload, headers) in raw_messages {
        let mut owned_headers = OwnedHeaders::new();
        for (header_key, header_value) in &headers {
            if header_key.trim().is_empty() {
                return Err("Kafka header key cannot be empty".to_string());
            }
            owned_headers = owned_headers
                .insert(rdkafka::message::Header { key: header_key.as_str(), value: header_value.as_deref() });
        }

        let mut record = FutureRecord::to(&request.target_topic).payload(&payload).headers(owned_headers);
        if let Some(key_bytes) = key.as_deref() {
            record = record.key(key_bytes);
        }
        let partition = if request.preserve_partition { Some(source_partition) } else { request.target_partition };
        if let Some(partition) = partition {
            record = record.partition(partition);
        }

        let timeout_secs = if connection.config.effective_query_timeout_secs() == 0 {
            30
        } else {
            connection.config.effective_query_timeout_secs()
        };
        let produce_timeout = Duration::from_secs(timeout_secs);
        match connection.producer.send(record, produce_timeout).await {
            Ok((partition, offset)) => {
                results.push(KafkaProduceResult { topic: request.target_topic.clone(), partition, offset })
            }
            Err((error, _)) => {
                return Err(format!(
                    "Kafka replay failed after sending {} of {} messages: {error}",
                    results.len(),
                    limit
                ));
            }
        }
    }

    Ok(KafkaReplayResult {
        source_topic: request.source_topic,
        target_topic: request.target_topic,
        requested: limit,
        sent: results.len(),
        results,
    })
}

pub fn ensure_topic_name(topic: &str) -> Result<(), String> {
    if topic.trim().is_empty() {
        return Err("Kafka topic is required".to_string());
    }
    Ok(())
}

fn topic_admin_result(results: Vec<Result<String, (String, RDKafkaErrorCode)>>, topic: &str) -> Result<(), String> {
    let Some(result) = results.into_iter().next() else {
        return Err(format!("Kafka admin operation returned no result for topic {topic}"));
    };
    result.map(|_| ()).map_err(|(topic_name, error)| format!("Kafka topic {topic_name}: {error}"))
}

fn target_partition_seeds(
    topic: &str,
    partition_seeds: Vec<KafkaPartitionSeed>,
    selected_partition: Option<i32>,
) -> Result<Vec<KafkaPartitionSeed>, String> {
    let Some(selected_partition) = selected_partition else {
        return Ok(partition_seeds);
    };
    let selected =
        partition_seeds.into_iter().filter(|partition| partition.partition == selected_partition).collect::<Vec<_>>();
    if selected.is_empty() {
        return Err(format!("Kafka partition metadata not found: {topic}[{selected_partition}]"));
    }
    Ok(selected)
}

fn kafka_message_to_view(message: &rdkafka::message::BorrowedMessage<'_>) -> KafkaMessage {
    let (key, key_encoding) = optional_bytes_to_view(message.key());
    let (payload, payload_encoding) = optional_bytes_to_view(message.payload());
    KafkaMessage {
        topic: message.topic().to_string(),
        partition: message.partition(),
        offset: message.offset(),
        timestamp: message.timestamp().to_millis(),
        key,
        key_encoding,
        payload,
        payload_encoding,
        headers: message
            .headers()
            .map(|headers| {
                (0..headers.count())
                    .map(|idx| headers.get(idx))
                    .map(|header| {
                        let (value, value_encoding) = optional_bytes_to_view(header.value);
                        KafkaHeader { key: header.key.to_string(), value, value_encoding }
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn optional_bytes_to_view(bytes: Option<&[u8]>) -> (Option<String>, Option<String>) {
    bytes.map(bytes_to_view).map_or((None, None), |(value, encoding)| (Some(value), Some(encoding)))
}

fn bytes_to_view(bytes: &[u8]) -> (String, String) {
    match std::str::from_utf8(bytes) {
        Ok(value) => (value.to_string(), "utf8".to_string()),
        Err(_) => (format!("0x{}", crate::db::hex_encode(bytes)), "hex".to_string()),
    }
}

fn effective_consume_start_mode(options: &KafkaConsumeOptions) -> KafkaConsumeStartMode {
    options.start_mode.clone().unwrap_or({
        if options.offset.is_some() {
            KafkaConsumeStartMode::Custom
        } else {
            KafkaConsumeStartMode::Earliest
        }
    })
}

fn preview_start_offset(
    start_mode: KafkaConsumeStartMode,
    requested_offset: Option<i64>,
    low_watermark: i64,
    high_watermark: i64,
    limit: usize,
) -> i64 {
    match start_mode {
        KafkaConsumeStartMode::Earliest => low_watermark,
        KafkaConsumeStartMode::Latest => {
            let latest_start = high_watermark.saturating_sub(limit as i64);
            latest_start.max(low_watermark)
        }
        KafkaConsumeStartMode::Custom => requested_offset.unwrap_or(low_watermark).max(low_watermark),
    }
}

fn sort_preview_messages(messages: &mut [KafkaMessage], start_mode: KafkaConsumeStartMode) {
    match start_mode {
        KafkaConsumeStartMode::Latest => {
            messages.sort_by(|left, right| {
                right
                    .timestamp
                    .cmp(&left.timestamp)
                    .then(right.offset.cmp(&left.offset))
                    .then(right.partition.cmp(&left.partition))
            });
        }
        KafkaConsumeStartMode::Earliest | KafkaConsumeStartMode::Custom => {
            messages.sort_by(|left, right| {
                left.timestamp
                    .cmp(&right.timestamp)
                    .then(left.offset.cmp(&right.offset))
                    .then(left.partition.cmp(&right.partition))
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::connection::DatabaseType;

    fn kafka_config() -> ConnectionConfig {
        ConnectionConfig {
            id: "kafka".to_string(),
            name: "Kafka".to_string(),
            db_type: DatabaseType::Kafka,
            driver_profile: None,
            driver_label: None,
            url_params: None,
            host: "127.0.0.1".to_string(),
            port: 9092,
            username: String::new(),
            password: String::new(),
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
    fn kafka_bootstrap_defaults_to_host_port() {
        let config = kafka_config();
        assert_eq!(kafka_bootstrap_servers(&config, "kafka.local", 19092), "kafka.local:19092");
    }

    #[test]
    fn kafka_bootstrap_can_come_from_url_params() {
        let mut config = kafka_config();
        config.url_params = Some("bootstrap.servers=a:9092,b:9092&client_id=dbx-test".to_string());
        assert_eq!(kafka_bootstrap_servers(&config, "ignored", 9092), "a:9092,b:9092");
    }

    #[test]
    fn parse_acl_resource_type_accepts_known_values() {
        assert!(parse_acl_resource_type(Some("topic")).is_ok());
        assert!(parse_acl_resource_type(Some("group")).is_ok());
        assert!(parse_acl_resource_type(None).is_ok());
        assert!(parse_acl_resource_type(Some("nope")).is_err());
    }

    #[test]
    fn empty_topic_names_are_rejected() {
        assert!(ensure_topic_name("").is_err());
        assert!(ensure_topic_name("  ").is_err());
        assert!(ensure_topic_name("events").is_ok());
    }

    #[test]
    fn latest_preview_start_offset_reads_recent_window() {
        assert_eq!(preview_start_offset(KafkaConsumeStartMode::Latest, None, 10, 200, 50), 150);
        assert_eq!(preview_start_offset(KafkaConsumeStartMode::Latest, None, 180, 200, 50), 180);
    }

    #[test]
    fn custom_preview_start_offset_uses_requested_offset() {
        assert_eq!(preview_start_offset(KafkaConsumeStartMode::Custom, Some(42), 10, 200, 50), 42);
        assert_eq!(preview_start_offset(KafkaConsumeStartMode::Custom, Some(1), 10, 200, 50), 10);
    }

    #[test]
    fn consume_start_mode_defaults_to_custom_when_offset_is_present() {
        let options = KafkaConsumeOptions {
            topic: "events".to_string(),
            partition: None,
            offset: Some(20),
            start_mode: None,
            limit: Some(50),
            timeout_ms: Some(1000),
        };
        assert_eq!(effective_consume_start_mode(&options), KafkaConsumeStartMode::Custom);
    }

    #[test]
    fn target_partition_seeds_keeps_only_selected_partition() {
        let seeds = vec![
            KafkaPartitionSeed { partition: 0, leader: 1, replicas: vec![1], isr: vec![1] },
            KafkaPartitionSeed { partition: 1, leader: 2, replicas: vec![2], isr: vec![2] },
        ];
        let selected = target_partition_seeds("events", seeds, Some(1)).unwrap();
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].partition, 1);
    }

    #[test]
    fn target_partition_seeds_rejects_unknown_selected_partition() {
        let seeds = vec![KafkaPartitionSeed { partition: 0, leader: 1, replicas: vec![1], isr: vec![1] }];
        assert!(target_partition_seeds("events", seeds, Some(2)).is_err());
    }

    #[test]
    fn latest_sort_orders_newest_messages_first() {
        let mut messages = vec![
            KafkaMessage {
                topic: "events".to_string(),
                partition: 0,
                offset: 10,
                timestamp: Some(1000),
                key: None,
                key_encoding: None,
                payload: None,
                payload_encoding: None,
                headers: Vec::new(),
            },
            KafkaMessage {
                topic: "events".to_string(),
                partition: 0,
                offset: 11,
                timestamp: Some(2000),
                key: None,
                key_encoding: None,
                payload: None,
                payload_encoding: None,
                headers: Vec::new(),
            },
        ];
        sort_preview_messages(&mut messages, KafkaConsumeStartMode::Latest);
        assert_eq!(messages[0].offset, 11);
    }

    #[test]
    fn compute_partition_lag_requires_committed_offset() {
        assert_eq!(compute_partition_lag(None, 100), None);
        assert_eq!(compute_partition_lag(Some(40), 100), Some(60));
        assert_eq!(compute_partition_lag(Some(120), 100), Some(0));
    }

    #[test]
    fn committed_offset_value_only_accepts_non_negative_offsets() {
        assert_eq!(committed_offset_value(Offset::Offset(12)), Some(12));
        assert_eq!(committed_offset_value(Offset::Invalid), None);
        assert_eq!(committed_offset_value(Offset::Beginning), None);
        assert_eq!(committed_offset_value(Offset::End), None);
    }

    #[test]
    fn build_partition_lags_keeps_unknown_when_commit_missing() {
        let partitions = vec![
            KafkaPartitionInfo {
                partition: 0,
                leader: 1,
                replicas: vec![1],
                isr: vec![1],
                low_watermark: 0,
                high_watermark: 50,
            },
            KafkaPartitionInfo {
                partition: 1,
                leader: 1,
                replicas: vec![1],
                isr: vec![1],
                low_watermark: 5,
                high_watermark: 80,
            },
        ];
        let lags = build_partition_lags("events", &partitions, &[(0, Some(10)), (1, None)]);
        assert_eq!(lags[0].lag, Some(40));
        assert_eq!(lags[0].committed_offset, Some(10));
        assert_eq!(lags[1].lag, None);
        assert_eq!(lags[1].committed_offset, None);
    }

    #[test]
    fn message_view_marks_binary_values() {
        assert_eq!(bytes_to_view(b"hello"), ("hello".to_string(), "utf8".to_string()));
        assert_eq!(bytes_to_view(&[0xff, 0x00]), ("0xff00".to_string(), "hex".to_string()));
    }
}
