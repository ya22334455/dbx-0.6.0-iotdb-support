export const FROZEN_DATA_COLUMN_COUNT = 1;

export interface HorizontalColumnWindow {
  start: number;
  end: number;
  beforeWidth: number;
  afterWidth: number;
}

export function frozenDataColumnWidth(offsets: number[], frozenCount: number): number {
  if (frozenCount <= 0 || offsets.length === 0) return 0;
  return offsets[Math.min(frozenCount, offsets.length - 1)] ?? 0;
}

export function scrollingColumnWindow(
  window: HorizontalColumnWindow,
  frozenCount: number,
  offsets: number[],
): HorizontalColumnWindow {
  if (frozenCount <= 0) return window;
  const start = Math.max(window.start, frozenCount);
  const frozenWidth = frozenDataColumnWidth(offsets, frozenCount);
  const startOffset = offsets[start] ?? frozenWidth;
  return {
    start,
    end: Math.max(start, window.end),
    beforeWidth: Math.max(0, startOffset - frozenWidth),
    afterWidth: window.afterWidth,
  };
}

export function frozenColumnScreenLeft(rowNumberWidth: number, offsets: number[], visibleColIdx: number): number {
  return rowNumberWidth + (offsets[visibleColIdx] ?? 0);
}

export function scrollingColumnScreenLeft(
  rowNumberWidth: number,
  offsets: number[],
  visibleColIdx: number,
  scrollLeft: number,
): number {
  return rowNumberWidth + (offsets[visibleColIdx] ?? 0) - scrollLeft;
}
