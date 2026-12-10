import assert from "node:assert/strict";
import test from "node:test";
import { nacosConfigPageHasMore, normalizeNacosConfigPage } from "../../apps/desktop/src/lib/nacosConfigPage.ts";
import {
  diagnoseNacosContent,
  matchSnippet,
  parseProperties,
  replaceAllLiteral,
  splitHighlight,
} from "../../apps/desktop/src/lib/nacosContentTools.ts";
import { filterSettingsSearch, type SettingsSearchEntry } from "../../apps/desktop/src/lib/settingsSearch.ts";

test("nacos page keeps server total and fetched count", () => {
  const page = normalizeNacosConfigPage({
    configs: [{ data_id: "a.yaml" }],
    total_count: 240,
    page_no: 1,
    page_size: 100,
    fetched_count: 100,
  });
  assert.equal(page.configs.length, 1);
  assert.equal(nacosConfigPageHasMore(page), true);
  const last = normalizeNacosConfigPage({
    configs: [],
    total_count: 240,
    page_no: 3,
    page_size: 100,
    fetched_count: 40,
  });
  assert.equal(nacosConfigPageHasMore(last), false);
});

test("legacy nacos list arrays still normalize", () => {
  const page = normalizeNacosConfigPage([{ data_id: "only" }], { page_no: 2, page_size: 50 });
  assert.equal(page.configs.length, 1);
  assert.equal(page.page_no, 2);
  assert.equal(page.fetched_count, 1);
});

test("highlight and replace keep surrounding text", () => {
  assert.deepEqual(splitHighlight("app.yaml", "yaml"), [
    { text: "app.", match: false },
    { text: "yaml", match: true },
  ]);
  const replaced = replaceAllLiteral("host: 127.0.0.1\nhost: 10.0.0.2", "host", "addr");
  assert.equal(replaced.count, 2);
  assert.equal(replaced.content, "addr: 127.0.0.1\naddr: 10.0.0.2");
  assert.equal(matchSnippet("a: 1\npassword: secret\nb: 2", "secret"), "password: secret");
});

test("yaml and properties diagnostics catch duplicate keys", () => {
  const yaml = diagnoseNacosContent("yaml", "server:\n  port: 1\n  port: 2\n");
  assert.equal(yaml.some((item) => item.message.includes("port")), true);
  const properties = diagnoseNacosContent("properties", "a=1\na=2\n");
  assert.equal(properties[0]?.line, 2);
  assert.deepEqual(parseProperties("a\\=b=1"), [{ line: 1, key: "a=b", value: "1" }]);
});

test("json diagnostic points at the broken line", () => {
  const issues = diagnoseNacosContent("json", "{\n  \"a\":\n}\n");
  assert.equal(issues.length, 1);
  assert.match(issues[0].message, /JSON|json|Expected|Unexpected|property/i);
});

test("settings search matches translated labels and descriptions", () => {
  const entries: SettingsSearchEntry[] = [
    {
      id: "production",
      tab: "editor",
      labelKey: "settings.protectProductionOpsWrites",
      extraKeys: ["settings.protectProductionOpsWritesDescription"],
    },
    { id: "font", tab: "editor", labelKey: "settings.fontFamily" },
  ];
  const translate = (key: string) =>
    ({
      "settings.protectProductionOpsWrites": "生产/未知环境运维写保护",
      "settings.protectProductionOpsWritesDescription": "写操作需要确认",
      "settings.fontFamily": "字体",
    })[key] ?? key;
  assert.deepEqual(
    filterSettingsSearch(entries, "生产", translate).map((entry) => entry.id),
    ["production"],
  );
  assert.deepEqual(filterSettingsSearch(entries, "  ", translate), []);
});
