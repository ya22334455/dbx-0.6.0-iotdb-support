export function visibleCellWhitespace(text: string): string {
  return text.replace(/ /g, "·").replace(/\t/g, "→");
}

export function replaceLiteral(source: string, query: string, replacement: string): string {
  if (!query) return source;
  const lower = source.toLowerCase();
  const needle = query.toLowerCase();
  let out = "";
  let index = 0;
  while (index < source.length) {
    const found = lower.indexOf(needle, index);
    if (found < 0) {
      out += source.slice(index);
      break;
    }
    out += source.slice(index, found) + replacement;
    index = found + needle.length;
  }
  return out;
}
