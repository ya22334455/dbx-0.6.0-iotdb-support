<script setup lang="ts">
import { onBeforeUnmount, ref, shallowRef, watch } from "vue";
import { json } from "@codemirror/lang-json";
import { defaultHighlightStyle, StreamLanguage, syntaxHighlighting } from "@codemirror/language";
import { search } from "@codemirror/search";
import { EditorState, Prec } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { basicSetup } from "codemirror";
import EditorSearchPanel from "@/components/editor/EditorSearchPanel.vue";
import { diagnoseNacosContent, parseProperties } from "@/lib/nacosContentTools";
import { normalizeNacosConfigType, type NacosConfigType } from "@/lib/nacosConfigType";
import { runTextToolAction, type TextToolAction } from "@/lib/textFormatters";

const content = defineModel<string>({ required: true });

const props = defineProps<{
  configType: string;
  dataId?: string;
  loading?: boolean;
}>();

const host = ref<HTMLElement | null>(null);
const view = shallowRef<EditorView | null>(null);
const searchPanelRef = ref<InstanceType<typeof EditorSearchPanel>>();
const pretty = ref(false);
const prettyText = ref("");
const prettyError = ref("");
const propertyTable = ref(false);
const formatting = ref(false);
let applyingExternal = false;

const diagnostics = ref(diagnoseNacosContent(resolvedType(), content.value));
const propertyRows = ref(parseProperties(content.value));

watch(
  () => props.dataId,
  () => {
    pretty.value = false;
    propertyTable.value = false;
    prettyError.value = "";
  },
);

watch(
  () => [content.value, props.configType, props.dataId] as const,
  () => {
    diagnostics.value = diagnoseNacosContent(resolvedType(), content.value);
    propertyRows.value = parseProperties(content.value);
    if (pretty.value) void refreshPretty();
    syncEditor(displayedText());
  },
);

watch(host, (element) => {
  if (!element || view.value) return;
  view.value = new EditorView({
    parent: element,
    state: EditorState.create({
      doc: displayedText(),
      extensions: editorExtensions(),
    }),
  });
});

onBeforeUnmount(() => {
  view.value?.destroy();
  view.value = null;
});

function resolvedType(): NacosConfigType {
  return normalizeNacosConfigType(props.configType, props.dataId || "");
}

function displayedText() {
  return pretty.value ? prettyText.value : content.value;
}

function formatAction(type = resolvedType()): TextToolAction | null {
  switch (type) {
    case "json":
      return "json-format";
    case "yaml":
      return "yaml-format";
    case "xml":
    case "html":
      return "xml-format";
    case "properties":
      return "properties-format";
    default:
      return null;
  }
}

function editorExtensions() {
  const type = resolvedType();
  return [
    Prec.highest(
      keymap.of([
        {
          key: "Mod-f",
          preventDefault: true,
          run: () => searchPanelRef.value?.openSearch() ?? false,
        },
        {
          key: "Mod-h",
          preventDefault: true,
          run: () => searchPanelRef.value?.openReplace() ?? false,
        },
      ]),
    ),
    basicSetup,
    search({
      top: true,
      createPanel: () => {
        const dom = document.createElement("span");
        dom.style.display = "none";
        return { dom };
      },
    }),
    syntaxHighlighting(defaultHighlightStyle),
    type === "json" ? json() : StreamLanguage.define(simpleMode(type) as never),
    EditorView.editable.of(!pretty.value),
    EditorView.theme({
      "&": { height: "100%", fontSize: "12px" },
      ".cm-scroller": { fontFamily: "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace" },
      ".cm-content": { minHeight: "100%" },
    }),
    EditorView.updateListener.of((update) => {
      if (!update.docChanged || pretty.value || applyingExternal) return;
      content.value = update.state.doc.toString();
    }),
  ];
}

function simpleMode(type: NacosConfigType) {
  return {
    token(stream: { match: (pattern: RegExp) => boolean; next: () => string | void; eol: () => boolean; skipToEnd: () => void }) {
      if (stream.match(/^\s+/)) return null;
      if (type === "yaml" || type === "properties") {
        if (stream.match(/#.*/)) return "comment";
      }
      if (type === "xml" || type === "html") {
        if (stream.match(/<!--[\s\S]*?-->/)) return "comment";
        if (stream.match(/<\/?[^>]+>/)) return "tagName";
      }
      if (stream.match(/^[^:#=\s][^:=]*?(?=\s*[:=])/)) return "propertyName";
      if (stream.match(/^(['"]).*?\1/)) return "string";
      if (stream.match(/^-?\d+(?:\.\d+)?/)) return "number";
      if (stream.match(/^(true|false|null)\b/)) return "atom";
      stream.next();
      return null;
    },
  };
}

function syncEditor(text: string) {
  const editor = view.value;
  if (!editor) return;
  const current = editor.state.doc.toString();
  if (current === text) return;
  applyingExternal = true;
  editor.dispatch({ changes: { from: 0, to: current.length, insert: text } });
  applyingExternal = false;
}

async function refreshPretty() {
  const action = formatAction();
  if (!action) {
    pretty.value = false;
    prettyError.value = "这个类型没有排版预览";
    return;
  }
  formatting.value = true;
  prettyError.value = "";
  try {
    prettyText.value = await runTextToolAction(action, content.value);
  } catch (error) {
    pretty.value = false;
    prettyError.value = error instanceof Error ? error.message : String(error);
  } finally {
    formatting.value = false;
    syncEditor(displayedText());
  }
}

async function togglePretty() {
  pretty.value = !pretty.value;
  propertyTable.value = false;
  if (pretty.value) await refreshPretty();
  else syncEditor(content.value);
  rebuildExtensions();
}

function applyPrettyToSource() {
  if (!pretty.value || !prettyText.value) return;
  content.value = prettyText.value;
  pretty.value = false;
  rebuildExtensions();
  syncEditor(content.value);
}

function togglePropertyTable() {
  propertyTable.value = !propertyTable.value;
  if (propertyTable.value) pretty.value = false;
}

function rebuildExtensions() {
  const editor = view.value;
  if (!editor) return;
  editor.setState(EditorState.create({ doc: displayedText(), extensions: editorExtensions() }));
}

function openSearch(): boolean {
  return searchPanelRef.value?.openSearch() ?? false;
}

defineExpose({ formatAction, openSearch });
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col gap-2" data-search-scope="editor">
    <div class="flex shrink-0 items-center gap-2 text-[11px] text-muted-foreground">
      <button
        type="button"
        class="h-6 rounded border px-2"
        :class="pretty ? 'bg-muted text-foreground' : ''"
        :disabled="formatting || !formatAction()"
        @click="togglePretty"
      >
        {{ formatting ? "排版中..." : pretty ? "关闭排版预览" : "美化查看" }}
      </button>
      <button
        v-if="pretty"
        type="button"
        class="h-6 rounded border px-2 text-foreground"
        @click="applyPrettyToSource"
      >
        把排版写回原文
      </button>
      <button
        v-if="resolvedType() === 'properties'"
        type="button"
        class="h-6 rounded border px-2"
        :class="propertyTable ? 'bg-muted text-foreground' : ''"
        @click="togglePropertyTable"
      >
        键值表
      </button>
      <span v-if="pretty">当前只改屏幕上的排版，保存仍使用原文。</span>
      <span v-else-if="loading">正在加载配置...</span>
      <span v-else>Ctrl+F 在正文里查找</span>
    </div>
    <p v-if="prettyError" class="shrink-0 text-[11px] text-destructive">{{ prettyError }}</p>
    <div v-if="diagnostics.length" class="max-h-20 shrink-0 overflow-auto rounded border border-amber-500/40 bg-amber-500/10 px-2 py-1 text-[11px]">
      <div v-for="item in diagnostics.slice(0, 8)" :key="`${item.line}-${item.message}`">
        第 {{ item.line }} 行：{{ item.message }}
      </div>
    </div>
    <div v-if="propertyTable" class="min-h-0 flex-1 overflow-auto rounded border">
      <table class="w-full text-left text-xs">
        <thead class="sticky top-0 bg-muted">
          <tr>
            <th class="w-12 px-2 py-1 font-medium">行</th>
            <th class="px-2 py-1 font-medium">键</th>
            <th class="px-2 py-1 font-medium">值</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="row in propertyRows" :key="`${row.line}-${row.key}`" class="border-t">
            <td class="px-2 py-1 text-muted-foreground">{{ row.line }}</td>
            <td class="px-2 py-1 font-mono">{{ row.key }}</td>
            <td class="px-2 py-1 font-mono break-all">{{ row.value }}</td>
          </tr>
        </tbody>
      </table>
      <div v-if="!propertyRows.length" class="px-3 py-6 text-center text-xs text-muted-foreground">没有键值行</div>
    </div>
    <div v-show="!propertyTable" class="relative min-h-0 flex-1 overflow-hidden rounded border">
      <div ref="host" class="h-full"></div>
      <EditorSearchPanel ref="searchPanelRef" :view="view" />
    </div>
  </div>
</template>
