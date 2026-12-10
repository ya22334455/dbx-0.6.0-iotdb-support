import { strict as assert } from "node:assert";
import test from "node:test";
import { filterLightDropdownItems } from "../../apps/desktop/src/lib/lightDropdownSearch.ts";
import {
  compactJsonText,
  formatJsonText,
  valueEditorActions,
} from "../../apps/desktop/src/lib/cellDetailPresentation.ts";
import { shortcutToCodeMirrorKey } from "../../apps/desktop/src/lib/shortcutRegistry.ts";

test("filters open-tab dropdown items by title", () => {
  const items = [
    { label: "orders", value: "1", title: "prod / public" },
    { label: "users", value: "2", title: "staging" },
    { label: "Format Tool", value: "3" },
  ];
  assert.deepEqual(
    filterLightDropdownItems(items, "ord").map((item) => item.value),
    ["1"],
  );
  assert.deepEqual(
    filterLightDropdownItems(items, "staging").map((item) => item.value),
    ["2"],
  );
  assert.deepEqual(filterLightDropdownItems(items, "  ").map((item) => item.value), ["1", "2", "3"]);
});

test("filters open-tab dropdown items by database section", () => {
  const items = [
    { label: "warn_area", value: "1", section: "bridata_dict" },
    { label: "vehicle_xy", value: "2", section: "bridata_dmp" },
  ];
  assert.deepEqual(filterLightDropdownItems(items, "dmp").map((item) => item.value), ["2"]);
});

test("compacts JSON beside pretty-print formatting", () => {
  const pretty = formatJsonText('{"b":2,"a":1}');
  assert.equal(pretty, '{\n  "b": 2,\n  "a": 1\n}');
  assert.equal(compactJsonText(pretty ?? ""), '{"b":2,"a":1}');
  assert.equal(compactJsonText("not json"), undefined);
  assert.deepEqual(valueEditorActions({ canSetNull: true, canFormatJson: true }), [
    "formatJson",
    "compactJson",
    "setNull",
    "restoreOriginal",
  ]);
});

test("maps Alt+/ completion shortcut to CodeMirror", () => {
  assert.equal(shortcutToCodeMirrorKey("Alt+/"), "Alt-/");
});
