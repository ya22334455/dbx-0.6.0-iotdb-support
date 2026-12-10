import type { ConnectionConfig, DatabaseType } from "@/types/database";

type ConnectionPresentationConfig = Pick<
  ConnectionConfig,
  | "db_type"
  | "driver_profile"
  | "driver_label"
  | "host"
  | "port"
  | "database"
  | "url_params"
  | "redis_connection_mode"
  | "redis_cluster_nodes"
  | "redis_sentinel_nodes"
  | "redis_sentinel_master"
>;
type ConnectionNamePresentationConfig = ConnectionPresentationConfig & Pick<ConnectionConfig, "name" | "id">;

const LOCAL_DATABASE_TYPES = new Set(["sqlite", "duckdb", "access"]);
const REDACTED_HOST_SEGMENT = "***";
const REDACTED_PORT = "****";

export function connectionIconType(connection?: Pick<ConnectionConfig, "db_type" | "driver_profile">): string {
  return connection?.driver_profile || connection?.db_type || "postgres";
}

export function connectionDriverLabel(connection?: Pick<ConnectionConfig, "db_type" | "driver_label">): string {
  return connection?.driver_label || connection?.db_type.toUpperCase() || "";
}

/** Format host:port with IPv6 brackets when needed. Does not invent values. */
export function formatHostPort(host: string, port?: number | null): string {
  const normalizedHost = host.trim();
  if (!normalizedHost) return "";
  const needsBrackets = normalizedHost.includes(":") && !normalizedHost.startsWith("[");
  const hostPart = needsBrackets ? `[${normalizedHost}]` : normalizedHost;
  if (port == null || !Number.isFinite(port) || port <= 0) return hostPart;
  return `${hostPart}:${port}`;
}

function firstUrlParam(params: string | undefined, keys: string[]): string | undefined {
  const trimmed = (params || "").trim().replace(/^\?/, "");
  if (!trimmed) return undefined;
  const parsed = new URLSearchParams(trimmed);
  for (const key of keys) {
    const value = parsed.get(key);
    if (value?.trim()) return value.trim();
  }
  return undefined;
}

function firstEndpointToken(value: string | undefined): string {
  return (
    (value || "")
      .split(/[\s,;]+/)
      .map((item) => item.trim())
      .find(Boolean) || ""
  );
}

function parseEndpointToken(token: string, defaultPort?: number): { host: string; port?: number } {
  const value = token.trim();
  if (!value) return { host: "" };

  if (value.startsWith("[")) {
    const end = value.indexOf("]");
    if (end > 0) {
      const host = value.slice(1, end);
      const portText = value.slice(end + 1).replace(/^:/, "");
      const port = Number(portText);
      if (portText && Number.isFinite(port) && port > 0) return { host, port };
      return { host, port: defaultPort };
    }
  }

  const lastColon = value.lastIndexOf(":");
  if (lastColon > 0 && value.indexOf(":") === lastColon) {
    const host = value.slice(0, lastColon);
    const port = Number(value.slice(lastColon + 1));
    if (host && Number.isFinite(port) && port > 0) return { host, port };
  }

  return { host: value, port: defaultPort };
}

/**
 * Real connection target for UI/copy/diagnose.
 * Prefer explicit multi-node fields (Kafka bootstrap / Redis cluster|sentinel)
 * when present; otherwise host:port. Never invent endpoints.
 */
export function connectionEndpointLabel(connection?: ConnectionPresentationConfig): string {
  if (!connection) return "";
  if (LOCAL_DATABASE_TYPES.has(connection.db_type)) {
    return connection.host || connection.database || "local";
  }

  if (connection.db_type === "kafka") {
    const bootstrap = firstUrlParam(connection.url_params, [
      "bootstrap.servers",
      "bootstrap_servers",
      "bootstrapServers",
    ]);
    if (bootstrap) return bootstrap;
  }

  if (connection.db_type === "redis") {
    const mode = connection.redis_connection_mode;
    const clusterNodes = connection.redis_cluster_nodes?.trim() || "";
    const sentinelNodes = connection.redis_sentinel_nodes?.trim() || "";
    if ((mode === "cluster" || (!mode && clusterNodes)) && clusterNodes) {
      return clusterNodes;
    }
    if ((mode === "sentinel" || (!mode && sentinelNodes)) && sentinelNodes) {
      const master = connection.redis_sentinel_master?.trim();
      return master ? `${sentinelNodes} (master ${master})` : sentinelNodes;
    }
  }

  if (connection.db_type === "s3") {
    const host = connection.host?.trim() || "";
    if (!host) return connection.database || "";
    const endpoint =
      host.startsWith("http://") || host.startsWith("https://")
        ? host.replace(/\/$/, "")
        : formatHostPort(host, connection.port);
    const region = firstUrlParam(connection.url_params, ["region", "aws_region", "awsRegion"]) || "us-east-1";
    const pathStyleRaw = firstUrlParam(connection.url_params, [
      "path_style",
      "pathStyle",
      "force_path_style",
      "forcePathStyle",
    ]);
    const profile = (connection.driver_profile || "").toLowerCase();
    const pathStyle =
      pathStyleRaw != null
        ? !["0", "false", "no", "off"].includes(pathStyleRaw.toLowerCase())
        : profile !== "aws" && profile !== "amazon" && profile !== "s3-aws";
    const style = pathStyle ? "path-style" : "virtual-host";
    const bucket = connection.database?.trim();
    return [endpoint, `region=${region}`, style, bucket ? `bucket=${bucket}` : ""].filter(Boolean).join(" · ");
  }

  if (connection.host?.trim()) {
    return formatHostPort(connection.host, connection.port);
  }
  return connection.database || "";
}

/** First concrete host/port usable for TCP diagnose. Empty when unknown. */
export function connectionPrimaryTcpTarget(connection?: ConnectionPresentationConfig): { host: string; port?: number } {
  if (!connection || LOCAL_DATABASE_TYPES.has(connection.db_type)) {
    return { host: "" };
  }

  if (connection.db_type === "kafka") {
    const bootstrap = firstUrlParam(connection.url_params, [
      "bootstrap.servers",
      "bootstrap_servers",
      "bootstrapServers",
    ]);
    const first = firstEndpointToken(bootstrap);
    if (first) {
      const parsed = parseEndpointToken(first, connection.port || 9092);
      if (parsed.host) return parsed;
    }
  }

  if (connection.db_type === "redis") {
    const mode = connection.redis_connection_mode;
    const clusterNodes = connection.redis_cluster_nodes?.trim() || "";
    const sentinelNodes = connection.redis_sentinel_nodes?.trim() || "";
    if ((mode === "cluster" || (!mode && clusterNodes)) && clusterNodes) {
      const parsed = parseEndpointToken(firstEndpointToken(clusterNodes), 6379);
      if (parsed.host) return parsed;
    }
    if ((mode === "sentinel" || (!mode && sentinelNodes)) && sentinelNodes) {
      const parsed = parseEndpointToken(firstEndpointToken(sentinelNodes), 26379);
      if (parsed.host) return parsed;
    }
  }

  const host = connection.host?.trim() || "";
  if (!host) return { host: "" };
  return {
    host: host.startsWith("[") && host.endsWith("]") ? host.slice(1, -1) : host,
    port: connection.port > 0 ? connection.port : undefined,
  };
}

/**
 * Copy-friendly connection identity for health/ops reports.
 * Example: `prod-es · Elasticsearch · 10.0.0.1:9200`
 * Does not include credentials. Falls back to id only when config is missing.
 */
export function connectionOpsLinkLabel(
  connection?: ConnectionNamePresentationConfig | null,
  fallbackId?: string,
): string {
  if (!connection) return fallbackId?.trim() || "-";
  const name = connection.name?.trim() || connection.id || fallbackId || "-";
  const type = connectionDriverLabel(connection) || connection.db_type || "-";
  const endpoint = connectionEndpointLabel(connection) || "-";
  return `${name} | ${type} | ${endpoint}`;
}

function redactConnectionHost(host: string): string {
  const normalizedHost = host.trim();
  if (!normalizedHost) return "";

  const unwrappedHost =
    normalizedHost.startsWith("[") && normalizedHost.endsWith("]") ? normalizedHost.slice(1, -1) : normalizedHost;
  const separator = unwrappedHost.includes(":") ? ":" : ".";
  const segments = unwrappedHost.split(separator).filter(Boolean);

  if (segments.length >= 3) {
    return [segments[0], ...segments.slice(1, -1).map(() => REDACTED_HOST_SEGMENT), segments[segments.length - 1]].join(
      separator,
    );
  }

  if (segments.length === 2) {
    return [segments[0], REDACTED_HOST_SEGMENT].join(separator);
  }

  return REDACTED_HOST_SEGMENT;
}

function redactEndpointToken(token: string): string {
  const parsed = parseEndpointToken(token);
  if (!parsed.host) return REDACTED_HOST_SEGMENT;
  const redactedHost = redactConnectionHost(parsed.host);
  if (parsed.port) {
    const endpointHost = redactedHost.includes(":") ? `[${redactedHost}]` : redactedHost;
    return `${endpointHost}:${REDACTED_PORT}`;
  }
  return redactedHost.includes(":") ? `[${redactedHost}]` : redactedHost;
}

export function connectionRedactedEndpointLabel(connection?: ConnectionPresentationConfig): string {
  if (!connection) return "";
  if (LOCAL_DATABASE_TYPES.has(connection.db_type)) {
    return connectionEndpointLabel(connection);
  }

  // S3 labels are "endpoint · region=… · style"; only redact the host/endpoint token.
  if (connection.db_type === "s3") {
    const host = connection.host?.trim() || "";
    if (!host) return connectionEndpointLabel(connection);
    const endpointPart =
      host.startsWith("http://") || host.startsWith("https://")
        ? host.replace(/\/$/, "")
        : formatHostPort(host, connection.port);
    const redactedEndpoint =
      host.startsWith("http://") || host.startsWith("https://")
        ? endpointPart.replace(/^(https?:\/\/)([^/?#]+)/i, (_, scheme, authority) => {
            const [hostPort, ...rest] = authority.split("/");
            return `${scheme}${redactEndpointToken(hostPort)}${rest.length ? "/" + rest.join("/") : ""}`;
          })
        : redactEndpointToken(endpointPart);
    const full = connectionEndpointLabel(connection);
    if (!full) return redactedEndpoint;
    const parts = full.split(" · ");
    parts[0] = redactedEndpoint;
    return parts.join(" · ");
  }

  const endpoint = connectionEndpointLabel(connection);
  if (!endpoint) return connection.database || "";

  // Multi-node lists (Kafka bootstrap / Redis nodes): redact each token separately.
  if (endpoint.includes(",") || endpoint.includes(";")) {
    const masterSuffixMatch = endpoint.match(/^(.*?)(\s+\(master\s+.+?\))$/i);
    const listPart = masterSuffixMatch ? masterSuffixMatch[1] : endpoint;
    const masterSuffix = masterSuffixMatch ? masterSuffixMatch[2] : "";
    const redactedList = listPart
      .split(/[\s,;]+/)
      .map((item) => item.trim())
      .filter(Boolean)
      .map((item) => redactEndpointToken(item))
      .join(",");
    return `${redactedList}${masterSuffix}`;
  }

  if (endpoint.includes(" (master ")) {
    const match = endpoint.match(/^(.*?)(\s+\(master\s+.+?\))$/i);
    if (match) return `${redactEndpointToken(match[1])}${match[2]}`;
  }

  return redactEndpointToken(endpoint);
}

export function connectionRedactedNameLabel(connection?: ConnectionNamePresentationConfig): string {
  const name = connection?.name.trim() || "";
  if (!connection || !name || LOCAL_DATABASE_TYPES.has(connection.db_type)) return name;

  const host = connection.host.trim();
  if (!host) return name;

  const unwrappedHost = host.startsWith("[") && host.endsWith("]") ? host.slice(1, -1) : host;
  const hostNames = new Set([host, unwrappedHost]);
  if (connection.port) {
    hostNames.add(`${host}:${connection.port}`);
    hostNames.add(formatHostPort(host, connection.port));
    if (unwrappedHost.includes(":")) {
      hostNames.add(`[${unwrappedHost}]:${connection.port}`);
    }
  }

  return hostNames.has(name) ? connectionRedactedEndpointLabel(connection) : name;
}

export function connectionUrlPlaceholder(dbType: DatabaseType): string {
  switch (dbType) {
    case "mysql":
    case "doris":
    case "starrocks":
      return "mysql://user:password@host:port/database";

    case "postgres":
    case "gaussdb":
    case "kwdb":
    case "yashandb":
    case "redshift":
      return "postgresql://user:password@host:port/database";

    case "redis":
      return "redis://:password@host:port/0";

    case "ftp":
      return "ftp://user:password@host:21/";
    case "s3":
      return "http://access_key:secret_key@host:9000/?region=us-east-1&path_style=true";

    case "kafka":
      return "kafka://host:9092";

    case "rabbitmq":
      return "amqp://user:password@host:5672/vhost";

    case "activemq":
      return "activemq://user:password@host:61616";

    case "rocketmq":
      return "rocketmq://host:9876";

    case "mqtt":
      return "mqtt://user:password@host:1883";

    case "nats":
      return "nats://user:password@host:4222";

    case "pulsar":
      return "pulsar://host:6650";

    case "nacos":
      return "nacos://user:password@host:8848";

    case "zookeeper":
      return "zookeeper://host:2181";

    case "sqlite":
      return "sqlite:///absolute/path/to/database.db";

    case "rqlite":
      return "http://user:password@host:4001";

    case "duckdb":
      return "duckdb:///absolute/path/to/database.duckdb";

    case "access":
      return "jdbc:ucanaccess:///absolute/path/to/database.accdb";

    case "mongodb":
      return "mongodb://user:password@host:port/database";

    case "clickhouse":
      return "clickhouse://user:password@host:port/database";

    case "sqlserver":
      return "mssql://user:password@host:port/database";

    case "oracle":
      return "oracle://user:password@host:port/service_name";

    case "elasticsearch":
      return "http://user:password@host:port";

    case "dameng":
      return "dm://user:password@host:port";

    case "tdengine":
      return "tdengine://user:password@host:6041/database";

    case "xugu":
      return "xugu://user:password@host:5138/database";

    case "iotdb":
      return "iotdb://user:password@host:6667/root.test";

    case "bigquery":
      return "bigquery://https://www.googleapis.com/bigquery/v2:443/project-id";

    case "iris":
      return "iris://user:password@host:port/namespace";

    case "jdbc":
      return "jdbc:mysql://host:3306/database";

    default:
      return "postgresql://user:password@host:port/database";
  }
}

export function connectionOptionSubtitle(connection?: ConnectionPresentationConfig): string {
  return [connectionDriverLabel(connection), connectionEndpointLabel(connection)].filter(Boolean).join(" · ");
}

export function connectionRedactedOptionSubtitle(connection?: ConnectionPresentationConfig): string {
  return [connectionDriverLabel(connection), connectionRedactedEndpointLabel(connection)].filter(Boolean).join(" · ");
}
