export const NACOS_CONFIG_TYPES = ["text", "json", "yaml", "properties", "xml", "html"] as const;

export type NacosConfigType = (typeof NACOS_CONFIG_TYPES)[number];

const EXTENSION_TYPE: Record<string, NacosConfigType> = {
  htm: "html",
  html: "html",
  json: "json",
  properties: "properties",
  props: "properties",
  xml: "xml",
  yaml: "yaml",
  yml: "yaml",
};

export function inferNacosConfigType(dataId: string): NacosConfigType {
  const extension =
    dataId
      .trim()
      .split(/[./\\]/)
      .pop()
      ?.toLowerCase() || "";
  return EXTENSION_TYPE[extension] ?? "text";
}

export function normalizeNacosConfigType(value: string | null | undefined, dataId = ""): NacosConfigType {
  const normalized = (value || "").trim().toLowerCase();
  if (normalized === "yml") return "yaml";
  if ((NACOS_CONFIG_TYPES as readonly string[]).includes(normalized)) return normalized as NacosConfigType;
  return inferNacosConfigType(dataId);
}
