import type { ConnectionConfig } from "@/types/database";
import { classifyConnectionEnvironment, type ConnectionEnvironment } from "@/lib/aiSqlExecutionPolicy";

export function connectionEnvironmentLabel(environment: ConnectionEnvironment): string {
  switch (environment) {
    case "production":
      return "生产环境";
    case "non_production":
      return "非生产环境";
    default:
      return "环境未知";
  }
}

export function describeConnectionRisk(connection?: ConnectionConfig | null): {
  environment: ConnectionEnvironment;
  label: string;
  isProductionLike: boolean;
} {
  const environment = connection ? classifyConnectionEnvironment(connection) : "unknown";
  return {
    environment,
    label: connectionEnvironmentLabel(environment),
    isProductionLike: environment !== "non_production",
  };
}

export function buildOpsDangerDetails(lines: Array<string | null | undefined>): string {
  return lines.filter((line): line is string => !!line && line.trim().length > 0).join("\n");
}
