const LINE_PATTERNS = [
  /\bLINE\s+(\d+)\b/i,
  /\bat\s+line\s*:?\s*(\d+)\b/i,
  /\bline\s*:?\s*(\d+)\b/i,
  /第\s*(\d+)\s*行/,
];

export function sqlErrorLine(message: string): number | null {
  for (const pattern of LINE_PATTERNS) {
    const match = message.match(pattern);
    if (!match) continue;
    const line = Number(match[1]);
    if (Number.isInteger(line) && line > 0) return line;
  }
  return null;
}
