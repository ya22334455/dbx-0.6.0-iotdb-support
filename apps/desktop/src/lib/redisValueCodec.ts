import { decode as decodeMsgpack } from "@msgpack/msgpack";
import { decompress as decompressZstd } from "./vendor/fzstd.js";

export const REDIS_VALUE_CODECS = ["hex", "base64", "gzip", "zstd", "msgpack"] as const;

export type RedisValueCodec = (typeof REDIS_VALUE_CODECS)[number];

export interface RedisCodecView {
  active: boolean;
  text: string;
  error: string;
  binary: boolean;
}

export const REDIS_CODEC_IDLE: RedisCodecView = { active: false, text: "", error: "", binary: false };

const MAX_DECODED_BYTES = 2_000_000;
const MAX_DECODED_CHARS = 1_000_000;

export function redisDisplayIsBinary(text: string): boolean {
  return /(?:^|[^\\])\\x[0-9a-fA-F]{2}/.test(text);
}

export function redisStoredBytesToDisplay(bytes: Uint8Array): { text: string; binary: boolean } {
  try {
    const text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
    return { text: text.replaceAll("\\", "\\\\"), binary: false };
  } catch {
    let text = "";
    for (const byte of bytes) {
      if (byte === 0x5c) text += "\\\\";
      else if (byte >= 0x20 && byte <= 0x7e) text += String.fromCharCode(byte);
      else text += `\\x${byte.toString(16).padStart(2, "0")}`;
    }
    return { text, binary: true };
  }
}

export async function decodeRedisValue(
  text: string,
  binary: boolean,
  codecs: RedisValueCodec[],
): Promise<{ text: string; binary: boolean }> {
  const steps = codecs.filter((codec) => REDIS_VALUE_CODECS.includes(codec));
  if (steps.length === 0) {
    return { text, binary };
  }

  let bytes = binary ? parseRedisBinaryDisplay(text) : parseRedisTextDisplay(text);
  for (const codec of steps) {
    bytes = await applyRedisCodec(bytes, codec);
    if (bytes.byteLength > MAX_DECODED_BYTES) {
      throw new Error("decoded value is too large");
    }
  }
  const displayed = bytesToDecodedText(bytes);
  if ([...displayed.text].length > MAX_DECODED_CHARS) {
    throw new Error("decoded value is too large");
  }
  return displayed;
}

async function applyRedisCodec(bytes: Uint8Array, codec: RedisValueCodec): Promise<Uint8Array> {
  if (codec === "hex") return decodeHex(bytesToCodecText(bytes));
  if (codec === "base64") return decodeBase64(bytesToCodecText(bytes));
  if (codec === "gzip") return inflateGzip(bytes);
  if (codec === "zstd") return decompressZstd(bytes);
  return msgpackToBytes(bytes);
}

function bytesToCodecText(bytes: Uint8Array): string {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    let text = "";
    for (const byte of bytes) text += String.fromCharCode(byte);
    return text;
  }
}

function bytesToDecodedText(bytes: Uint8Array): { text: string; binary: boolean } {
  try {
    return { text: new TextDecoder("utf-8", { fatal: true }).decode(bytes), binary: false };
  } catch {
    return { text: redisStoredBytesToDisplay(bytes).text, binary: true };
  }
}

function parseRedisTextDisplay(text: string): Uint8Array {
  return new TextEncoder().encode(text.replaceAll("\\\\", "\\"));
}

function parseRedisBinaryDisplay(text: string): Uint8Array {
  const out: number[] = [];
  for (let index = 0; index < text.length; index += 1) {
    const char = text[index];
    if (char === "\\" && text[index + 1] === "\\") {
      out.push(0x5c);
      index += 1;
      continue;
    }
    if (char === "\\" && text[index + 1] === "x") {
      const hex = text.slice(index + 2, index + 4);
      if (!/^[0-9a-fA-F]{2}$/.test(hex)) throw new Error("invalid binary escape");
      out.push(Number.parseInt(hex, 16));
      index += 3;
      continue;
    }
    const code = text.charCodeAt(index);
    if (code > 0x7e) throw new Error("invalid binary escape");
    out.push(code);
  }
  return Uint8Array.from(out);
}

function decodeHex(text: string): Uint8Array {
  const cleaned = text.replace(/\s+/g, "").replace(/^0x/i, "");
  if (!cleaned || cleaned.length % 2 !== 0 || /[^0-9a-fA-F]/.test(cleaned)) {
    throw new Error("invalid hex");
  }
  const out = new Uint8Array(cleaned.length / 2);
  for (let index = 0; index < out.length; index += 1) {
    out[index] = Number.parseInt(cleaned.slice(index * 2, index * 2 + 2), 16);
  }
  return out;
}

function decodeBase64(text: string): Uint8Array {
  const cleaned = text.replace(/\s+/g, "").replace(/-/g, "+").replace(/_/g, "/");
  if (!cleaned || /[^A-Za-z0-9+/=]/.test(cleaned)) throw new Error("invalid base64");
  const padded = cleaned.length % 4 === 0 ? cleaned : `${cleaned}${"=".repeat(4 - (cleaned.length % 4))}`;
  const binary = atob(padded);
  const out = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) out[index] = binary.charCodeAt(index);
  return out;
}

async function inflateGzip(bytes: Uint8Array): Promise<Uint8Array> {
  if (typeof DecompressionStream !== "function") {
    throw new Error("gzip is unavailable");
  }
  try {
    const buffer = new ArrayBuffer(bytes.byteLength);
    new Uint8Array(buffer).set(bytes);
    const stream = new Blob([buffer]).stream().pipeThrough(new DecompressionStream("gzip"));
    return new Uint8Array(await new Response(stream).arrayBuffer());
  } catch {
    throw new Error("invalid gzip");
  }
}

function msgpackToBytes(bytes: Uint8Array): Uint8Array {
  let value: unknown;
  try {
    value = decodeMsgpack(bytes);
  } catch {
    throw new Error("invalid MessagePack");
  }
  if (value instanceof Uint8Array) return value;
  return new TextEncoder().encode(formatMsgpack(value));
}

function formatMsgpack(value: unknown): string {
  if (typeof value === "string") return value;
  if (typeof value === "number" || typeof value === "boolean" || value == null) return String(value);
  try {
    return JSON.stringify(value, null, 2);
  } catch {
    return String(value);
  }
}
