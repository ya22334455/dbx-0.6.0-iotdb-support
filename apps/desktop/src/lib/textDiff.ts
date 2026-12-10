export type SideBySideDiffKind = "same" | "added" | "removed" | "modified";

export interface SideBySideDiffRow {
  kind: SideBySideDiffKind;
  leftLine: number | null;
  rightLine: number | null;
  leftText: string;
  rightText: string;
}

export interface SideBySideDiffResult {
  rows: SideBySideDiffRow[];
  added: number;
  removed: number;
  modified: number;
  same: number;
  identical: boolean;
}

const MAX_LCS_CELLS = 400_000;

function splitLines(text: string): string[] {
  if (!text) return [];
  return text.replace(/\r\n/g, "\n").replace(/\r/g, "\n").split("\n");
}

type RawOp = {
  kind: "same" | "added" | "removed";
  leftLine: number | null;
  rightLine: number | null;
  text: string;
};

function computeRawOps(left: string[], right: string[]): RawOp[] {
  let prefix = 0;
  while (prefix < left.length && prefix < right.length && left[prefix] === right[prefix]) {
    prefix += 1;
  }

  let leftEnd = left.length;
  let rightEnd = right.length;
  while (leftEnd > prefix && rightEnd > prefix && left[leftEnd - 1] === right[rightEnd - 1]) {
    leftEnd -= 1;
    rightEnd -= 1;
  }

  const ops: RawOp[] = [];
  for (let i = 0; i < prefix; i += 1) {
    ops.push({ kind: "same", leftLine: i + 1, rightLine: i + 1, text: left[i] ?? "" });
  }

  const midLeft = left.slice(prefix, leftEnd);
  const midRight = right.slice(prefix, rightEnd);
  const m = midLeft.length;
  const n = midRight.length;

  if (m === 0) {
    for (let j = 0; j < n; j += 1) {
      ops.push({ kind: "added", leftLine: null, rightLine: prefix + j + 1, text: midRight[j] ?? "" });
    }
  } else if (n === 0) {
    for (let i = 0; i < m; i += 1) {
      ops.push({ kind: "removed", leftLine: prefix + i + 1, rightLine: null, text: midLeft[i] ?? "" });
    }
  } else if (m * n <= MAX_LCS_CELLS) {
    const stride = n + 1;
    const dp = new Uint32Array((m + 1) * stride);
    for (let i = m - 1; i >= 0; i -= 1) {
      const rowOffset = i * stride;
      const nextRowOffset = (i + 1) * stride;
      for (let j = n - 1; j >= 0; j -= 1) {
        if (midLeft[i] === midRight[j]) {
          dp[rowOffset + j] = (dp[nextRowOffset + j + 1] ?? 0) + 1;
        } else {
          const down = dp[nextRowOffset + j] ?? 0;
          const rightVal = dp[rowOffset + j + 1] ?? 0;
          dp[rowOffset + j] = down >= rightVal ? down : rightVal;
        }
      }
    }

    let i = 0;
    let j = 0;
    while (i < m && j < n) {
      if (midLeft[i] === midRight[j]) {
        ops.push({ kind: "same", leftLine: prefix + i + 1, rightLine: prefix + j + 1, text: midLeft[i] ?? "" });
        i += 1;
        j += 1;
      } else if ((dp[(i + 1) * stride + j] ?? 0) >= (dp[i * stride + j + 1] ?? 0)) {
        ops.push({ kind: "removed", leftLine: prefix + i + 1, rightLine: null, text: midLeft[i] ?? "" });
        i += 1;
      } else {
        ops.push({ kind: "added", leftLine: null, rightLine: prefix + j + 1, text: midRight[j] ?? "" });
        j += 1;
      }
    }
    while (i < m) {
      ops.push({ kind: "removed", leftLine: prefix + i + 1, rightLine: null, text: midLeft[i] ?? "" });
      i += 1;
    }
    while (j < n) {
      ops.push({ kind: "added", leftLine: null, rightLine: prefix + j + 1, text: midRight[j] ?? "" });
      j += 1;
    }
  } else {
    // Bounded fallback for very large files to keep UI responsive.
    const maxLen = Math.max(m, n);
    for (let k = 0; k < maxLen; k += 1) {
      const hasL = k < m;
      const hasR = k < n;
      if (hasL && hasR && midLeft[k] === midRight[k]) {
        ops.push({ kind: "same", leftLine: prefix + k + 1, rightLine: prefix + k + 1, text: midLeft[k] ?? "" });
      } else {
        if (hasL) ops.push({ kind: "removed", leftLine: prefix + k + 1, rightLine: null, text: midLeft[k] ?? "" });
        if (hasR) ops.push({ kind: "added", leftLine: null, rightLine: prefix + k + 1, text: midRight[k] ?? "" });
      }
    }
  }

  for (let i = leftEnd, j = rightEnd; i < left.length && j < right.length; i += 1, j += 1) {
    ops.push({ kind: "same", leftLine: i + 1, rightLine: j + 1, text: left[i] ?? "" });
  }

  return ops;
}

export function computeSideBySideDiff(beforeText: string, afterText: string): SideBySideDiffResult {
  const left = splitLines(beforeText);
  const right = splitLines(afterText);
  const ops = computeRawOps(left, right);

  const rows: SideBySideDiffRow[] = [];
  let added = 0;
  let removed = 0;
  let modified = 0;
  let same = 0;

  let idx = 0;
  while (idx < ops.length) {
    const op = ops[idx];
    if (!op) break;
    if (op.kind === "same") {
      rows.push({
        kind: "same",
        leftLine: op.leftLine,
        rightLine: op.rightLine,
        leftText: op.text,
        rightText: op.text,
      });
      same += 1;
      idx += 1;
      continue;
    }

    const removedRun: RawOp[] = [];
    const addedRun: RawOp[] = [];
    while (idx < ops.length && ops[idx]?.kind !== "same") {
      const current = ops[idx];
      if (!current) break;
      if (current.kind === "removed") removedRun.push(current);
      else addedRun.push(current);
      idx += 1;
    }

    const paired = Math.min(removedRun.length, addedRun.length);
    for (let k = 0; k < paired; k += 1) {
      const l = removedRun[k]!;
      const r = addedRun[k]!;
      rows.push({
        kind: "modified",
        leftLine: l.leftLine,
        rightLine: r.rightLine,
        leftText: l.text,
        rightText: r.text,
      });
      modified += 1;
    }
    for (let k = paired; k < removedRun.length; k += 1) {
      const l = removedRun[k]!;
      rows.push({
        kind: "removed",
        leftLine: l.leftLine,
        rightLine: null,
        leftText: l.text,
        rightText: "",
      });
      removed += 1;
    }
    for (let k = paired; k < addedRun.length; k += 1) {
      const r = addedRun[k]!;
      rows.push({
        kind: "added",
        leftLine: null,
        rightLine: r.rightLine,
        leftText: "",
        rightText: r.text,
      });
      added += 1;
    }
  }

  return {
    rows,
    added,
    removed,
    modified,
    same,
    identical: added === 0 && removed === 0 && modified === 0,
  };
}
