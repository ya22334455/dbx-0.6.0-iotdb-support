export interface CellConversion {
  id: string;
  labelKey: string;
  value: string;
}

function pad(value: number): string {
  return String(value).padStart(2, "0");
}

function formatUtcDateTime(ms: number): string {
  const date = new Date(ms);
  return `${date.getUTCFullYear()}-${pad(date.getUTCMonth() + 1)}-${pad(date.getUTCDate())} ${pad(date.getUTCHours())}:${pad(date.getUTCMinutes())}:${pad(date.getUTCSeconds())} UTC`;
}

function unixMillis(text: string): number | null {
  if (/^\d{10}$/.test(text)) return Number(text) * 1000;
  if (/^\d{12,13}$/.test(text)) return Number(text);
  return null;
}

function looksLikeText(value: string): boolean {
  if (!value || value.includes("\uFFFD")) return false;
  let printable = 0;
  for (const char of value) {
    const code = char.codePointAt(0) ?? 0;
    if (code === 9 || code === 10 || code === 13 || code >= 32) printable += 1;
  }
  return printable / value.length > 0.9;
}

function decodeBase64(text: string): string | null {
  if (typeof atob !== "function") return null;
  try {
    const binary = atob(text);
    const bytes = Uint8Array.from(binary, (char) => char.charCodeAt(0));
    return new TextDecoder("utf-8", { fatal: false }).decode(bytes);
  } catch {
    return null;
  }
}

export function inferCellConversions(value: unknown): CellConversion[] {
  if (value == null) return [];
  const text = String(value).trim();
  if (!text || text.length > 20_000) return [];

  const conversions: CellConversion[] = [];
  const millis = unixMillis(text);
  if (millis != null) {
    const date = new Date(millis);
    const year = date.getUTCFullYear();
    if (!Number.isNaN(date.getTime()) && year >= 1980 && year <= 2100) {
      conversions.push({ id: "datetime", labelKey: "grid.convertDateTime", value: formatUtcDateTime(millis) });
    }
  }

  if ((text.startsWith("{") && text.endsWith("}")) || (text.startsWith("[") && text.endsWith("]"))) {
    try {
      const parsed = JSON.parse(text) as unknown;
      if (parsed && typeof parsed === "object") {
        const pretty = JSON.stringify(parsed, null, 2);
        if (pretty !== text) conversions.push({ id: "json", labelKey: "grid.convertJson", value: pretty });
      }
    } catch {
      /* not JSON */
    }
  }

  if (text.length >= 16 && text.length % 4 === 0 && /^[A-Za-z0-9+/]+={0,2}$/.test(text)) {
    const decoded = decodeBase64(text);
    if (decoded && decoded !== text && looksLikeText(decoded)) {
      conversions.push({ id: "base64", labelKey: "grid.convertBase64", value: decoded.slice(0, 500) });
    }
  }

  if (/^https?:\/\//i.test(text)) {
    try {
      const url = new URL(text);
      if ([...url.searchParams.keys()].length > 0) {
        const params = [...url.searchParams.entries()].map(([key, item]) => `${key}=${item}`).join("\n");
        conversions.push({ id: "url", labelKey: "grid.convertUrl", value: params });
      }
    } catch {
      /* not a URL */
    }
  }

  if (!millis && /^-?\d{1,18}$/.test(text)) {
    try {
      const number = BigInt(text);
      if (number > 15n || number < -15n) {
        const hex = number < 0n ? `-0x${(-number).toString(16)}` : `0x${number.toString(16)}`;
        conversions.push({ id: "hex", labelKey: "grid.convertHex", value: hex });
      }
    } catch {
      /* ignore */
    }
  }

  return conversions.slice(0, 4);
}
