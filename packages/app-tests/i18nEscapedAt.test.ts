import test from "node:test";
import assert from "node:assert/strict";
import en from "@/i18n/locales/en";
import es from "@/i18n/locales/es";
import it from "@/i18n/locales/it";
import ptBR from "@/i18n/locales/pt-BR";
import zhCN from "@/i18n/locales/zh-CN";
import zhTW from "@/i18n/locales/zh-TW";

function collectUnescapedAtKeys(obj: unknown, prefix = ""): string[] {
  const hits: string[] = [];
  if (typeof obj === "string") {
    // vue-i18n treats bare '@' as linked message syntax; literal '@' must be escaped as {'@'}.
    const stripped = obj.replace(/\{'@'\}/g, "");
    if (stripped.includes("@")) hits.push(`${prefix}: ${obj}`);
    return hits;
  }
  if (obj && typeof obj === "object") {
    for (const [key, value] of Object.entries(obj)) {
      hits.push(...collectUnescapedAtKeys(value, prefix ? `${prefix}.${key}` : key));
    }
  }
  return hits;
}

test("all i18n locale strings escape literal '@' for vue-i18n", () => {
  for (const [name, locale] of [
    ["en", en],
    ["es", es],
    ["it", it],
    ["pt-BR", ptBR],
    ["zh-CN", zhCN],
    ["zh-TW", zhTW],
  ] as const) {
    assert.deepEqual(collectUnescapedAtKeys(locale, name), []);
  }
});

test("sqlite extension hint and placeholder escape literal '|' for vue-i18n", () => {
  for (const locale of [en, it, ptBR, zhCN, zhTW]) {
    const conn = (locale as { connection?: { sqliteExtensionsHint?: string; sqliteExtensionsPlaceholder?: string } })
      .connection;
    if (conn?.sqliteExtensionsHint) {
      assert.equal(conn.sqliteExtensionsHint.replace(/\{'\|'\}/g, "").includes("|"), false);
    }
    if (conn?.sqliteExtensionsPlaceholder) {
      assert.equal(conn.sqliteExtensionsPlaceholder.replace(/\{'\|'\}/g, "").includes("|"), false);
    }
  }
});
