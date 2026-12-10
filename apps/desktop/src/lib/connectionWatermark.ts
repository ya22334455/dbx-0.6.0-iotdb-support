import { classifyConnectionEnvironment } from "./aiSqlExecutionPolicy";
import type { ConnectionConfig } from "@/types/database";

export interface ResolvedWorkspaceWatermark {
  text: string;
  color: string;
  fontSize: number;
}

export function resolveWorkspaceWatermark(
  connection: ConnectionConfig | undefined,
  enabled = true,
): ResolvedWorkspaceWatermark | null {
  if (!enabled || !connection) return null;
  if (classifyConnectionEnvironment(connection) !== "production") return null;
  const label = connection.name?.trim();
  return {
    text: label ? `PRODUCTION | ${label}` : "PRODUCTION",
    color: connection.color?.trim() || "#ef4444",
    fontSize: 14,
  };
}

function escapeXml(text: string): string {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&apos;");
}

export function buildWatermarkSvgDataUrl(watermark: ResolvedWorkspaceWatermark, isDark: boolean): string {
  const safeText = escapeXml(watermark.text.slice(0, 48));
  const opacity = isDark ? 0.08 : 0.06;
  const tileWidth = Math.max(240, Math.min(420, safeText.length * 10 + 120));
  const tileHeight = 160;
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" width="${tileWidth}" height="${tileHeight}" viewBox="0 0 ${tileWidth} ${tileHeight}">` +
    `<text x="50%" y="50%" text-anchor="middle" dominant-baseline="middle" ` +
    `transform="rotate(-24 ${tileWidth / 2} ${tileHeight / 2})" ` +
    `fill="${escapeXml(watermark.color)}" fill-opacity="${opacity}" ` +
    `font-family="ui-sans-serif, system-ui, -apple-system, sans-serif" font-size="${watermark.fontSize}" font-weight="600" letter-spacing="1.5">` +
    `${safeText}</text></svg>`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;
}
