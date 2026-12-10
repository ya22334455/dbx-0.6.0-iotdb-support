import { Decoration, EditorView, ViewPlugin, type DecorationSet, type ViewUpdate } from "@codemirror/view";

const spaceMark = Decoration.mark({ class: "cm-visible-space" });
const tabMark = Decoration.mark({ class: "cm-visible-tab" });
const MAX_SCAN = 8000;

function buildDecorations(view: EditorView): DecorationSet {
  const ranges = [];
  for (const { from, to } of view.visibleRanges) {
    const text = view.state.sliceDoc(from, Math.min(to, from + MAX_SCAN));
    for (let index = 0; index < text.length; index += 1) {
      const char = text[index];
      if (char === " ") ranges.push(spaceMark.range(from + index, from + index + 1));
      else if (char === "\t") ranges.push(tabMark.range(from + index, from + index + 1));
    }
  }
  return Decoration.set(ranges);
}

const whitespacePlugin = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;

    constructor(view: EditorView) {
      this.decorations = buildDecorations(view);
    }

    update(update: ViewUpdate) {
      if (update.docChanged || update.viewportChanged) this.decorations = buildDecorations(update.view);
    }
  },
  { decorations: (value) => value.decorations },
);

const whitespaceTheme = EditorView.baseTheme({
  ".cm-visible-space": {
    backgroundImage:
      "radial-gradient(circle, color-mix(in srgb, currentColor 50%, transparent) 0.8px, transparent 0.95px)",
    backgroundRepeat: "no-repeat",
    backgroundPosition: "center",
    backgroundSize: "1ch 100%",
  },
  ".cm-visible-tab": {
    backgroundImage: "linear-gradient(to right, color-mix(in srgb, currentColor 40%, transparent) 1px, transparent 1px)",
    backgroundRepeat: "no-repeat",
    backgroundPosition: "left center",
    backgroundSize: "100% 1px",
  },
});

export function visibleWhitespaceExtension() {
  return [whitespacePlugin, whitespaceTheme];
}
