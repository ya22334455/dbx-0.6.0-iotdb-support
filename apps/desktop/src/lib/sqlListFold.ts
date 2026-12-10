const LIST_OPENER = /\b(?:IN|VALUES)\s*\(/gi;

function matchingParen(doc: string, openIndex: number): number | null {
  let depth = 0;
  let inSingle = false;
  let inDouble = false;
  for (let index = openIndex; index < doc.length; index += 1) {
    const char = doc[index];
    if (char === "'" && !inDouble) {
      if (inSingle && doc[index + 1] === "'") {
        index += 1;
        continue;
      }
      inSingle = !inSingle;
      continue;
    }
    if (char === '"' && !inSingle) {
      inDouble = !inDouble;
      continue;
    }
    if (inSingle || inDouble) continue;
    if (char === "(") depth += 1;
    else if (char === ")") {
      depth -= 1;
      if (depth === 0) return index;
    }
  }
  return null;
}

export function sqlListFoldRange(doc: string, lineFrom: number): { from: number; to: number } | null {
  const lineBreak = doc.indexOf("\n", lineFrom);
  const lineEnd = lineBreak === -1 ? doc.length : lineBreak;
  const line = doc.slice(lineFrom, lineEnd);
  LIST_OPENER.lastIndex = 0;
  let match: RegExpExecArray | null;
  while ((match = LIST_OPENER.exec(line))) {
    const openIndex = lineFrom + match.index + match[0].length - 1;
    const closeIndex = matchingParen(doc, openIndex);
    if (closeIndex != null && closeIndex > lineEnd) {
      return { from: openIndex + 1, to: closeIndex };
    }
  }
  return null;
}
