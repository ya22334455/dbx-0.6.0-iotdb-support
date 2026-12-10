export type TerminalSearchLine = {
  y: number;
  text: string;
};

export type TerminalSearchMatch = {
  y: number;
  start: number;
  length: number;
};

export function stripAnsi(text: string): string {
  return text.replace(/\u001B\[[0-9;?]*[ -/]*[@-~]|\u001B[@-Z\\-_]/g, "");
}

export function findMatchesInLines(
  lines: TerminalSearchLine[],
  query: string,
  caseSensitive = false,
): TerminalSearchMatch[] {
  const needle = query.trim();
  if (!needle) return [];
  const search = caseSensitive ? needle : needle.toLocaleLowerCase();
  const matches: TerminalSearchMatch[] = [];
  for (const line of lines) {
    const haystack = caseSensitive ? line.text : line.text.toLocaleLowerCase();
    let from = 0;
    while (from <= haystack.length - search.length) {
      const index = haystack.indexOf(search, from);
      if (index < 0) break;
      matches.push({ y: line.y, start: index, length: needle.length });
      from = index + Math.max(1, search.length);
    }
  }
  return matches;
}

export function nextMatchIndex(current: number, length: number, direction: 1 | -1): number {
  if (length <= 0) return -1;
  if (current < 0) return direction > 0 ? 0 : length - 1;
  return (current + direction + length) % length;
}
