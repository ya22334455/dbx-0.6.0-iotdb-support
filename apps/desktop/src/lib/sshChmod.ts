export type ChmodClass = "owner" | "group" | "other";
export type ChmodBit = "r" | "w" | "x";

export type ChmodBits = Record<ChmodClass, Record<ChmodBit, boolean>>;

const CLASSES: ChmodClass[] = ["owner", "group", "other"];
const BITS: ChmodBit[] = ["r", "w", "x"];
const BIT_VALUE: Record<ChmodBit, number> = { r: 4, w: 2, x: 1 };

export function emptyChmodBits(): ChmodBits {
  return {
    owner: { r: false, w: false, x: false },
    group: { r: false, w: false, x: false },
    other: { r: false, w: false, x: false },
  };
}

export function chmodBitsFromMode(mode: number): ChmodBits {
  const bits = emptyChmodBits();
  const unix = mode & 0o777;
  for (const [index, group] of CLASSES.entries()) {
    const triplet = (unix >> ((2 - index) * 3)) & 0o7;
    bits[group].r = (triplet & 4) !== 0;
    bits[group].w = (triplet & 2) !== 0;
    bits[group].x = (triplet & 1) !== 0;
  }
  return bits;
}

export function chmodModeFromBits(bits: ChmodBits): number {
  let mode = 0;
  for (const group of CLASSES) {
    mode <<= 3;
    for (const bit of BITS) {
      if (bits[group][bit]) mode |= BIT_VALUE[bit];
    }
  }
  return mode;
}

export function formatChmodOctal(mode: number): string {
  return (mode & 0o777).toString(8).padStart(3, "0");
}

export function parseChmodOctal(value: string): number | null {
  const trimmed = value.trim();
  if (!/^[0-7]{3,4}$/.test(trimmed)) return null;
  const parsed = Number.parseInt(trimmed.slice(-3), 8);
  return Number.isInteger(parsed) ? parsed : null;
}

export function defaultChmodMode(kind: "file" | "directory" | string): number {
  return kind === "directory" ? 0o755 : 0o644;
}

export function formatChmodCommand(paths: string[], mode: number, recursive = false): string {
  const octal = formatChmodOctal(mode);
  const quoted = paths
    .map((path) => path.trim())
    .filter(Boolean)
    .map((path) => `'${path.replace(/'/g, `'\\''`)}'`);
  if (!quoted.length) return "";
  return `chmod ${recursive ? "-R " : ""}${octal} ${quoted.join(" ")}`;
}
