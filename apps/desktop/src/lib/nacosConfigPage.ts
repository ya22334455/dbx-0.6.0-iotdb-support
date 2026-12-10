import type { NacosConfigInfo, NacosConfigQuery } from "@/lib/tauri";

export interface NacosConfigPage {
  configs: NacosConfigInfo[];
  total_count: number;
  page_no: number;
  page_size: number;
  fetched_count: number;
}

export function normalizeNacosConfigPage(
  payload: unknown,
  fallback?: Pick<NacosConfigQuery, "page_no" | "page_size">,
): NacosConfigPage {
  if (Array.isArray(payload)) {
    return {
      configs: payload as NacosConfigInfo[],
      total_count: payload.length,
      page_no: fallback?.page_no ?? 1,
      page_size: fallback?.page_size ?? payload.length,
      fetched_count: payload.length,
    };
  }
  const record = payload && typeof payload === "object" ? (payload as Record<string, unknown>) : {};
  const configs = Array.isArray(record.configs) ? (record.configs as NacosConfigInfo[]) : [];
  return {
    configs,
    total_count: finiteNumber(record.total_count, configs.length),
    page_no: finiteNumber(record.page_no, fallback?.page_no ?? 1),
    page_size: finiteNumber(record.page_size, fallback?.page_size ?? configs.length),
    fetched_count: finiteNumber(record.fetched_count, configs.length),
  };
}

export function nacosConfigPageHasMore(page: NacosConfigPage): boolean {
  const seen = Math.max(0, page.page_no - 1) * page.page_size + page.fetched_count;
  if (page.total_count > seen) return true;
  return page.page_size > 0 && page.fetched_count >= page.page_size && page.total_count <= page.fetched_count;
}

function finiteNumber(value: unknown, fallback: number): number {
  return typeof value === "number" && Number.isFinite(value) ? value : fallback;
}
