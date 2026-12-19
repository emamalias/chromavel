// The docked panels' widths (SPEC-EDT-006 FR-36 – FR-40): a stored width is shown within
// its panel's limits and so that the canvas keeps 320 CSS px, shrinking the Properties
// panel first; a panel never resized keeps SPEC-EDT-010's width, which the style sheet
// gives it. While the middle row is under 800 CSS px the panels overlay the canvas with
// that requirement's widths and are not resizable.

import { PANEL_LIMITS, type PanelPreference, type PanelSide } from "../stores/preferences";

/** The canvas is never made narrower than this by a panel's width (FR-37). */
export const CANVAS_MIN = 320;

/** Below this middle-row width the panels overlay the canvas (SPEC-EDT-010 FR-11). */
export const OVERLAY_BELOW = 800;

/** A handle's arrow-key step in CSS px (FR-38). */
export const RESIZE_STEP = 16;

const SHRINK_ORDER: PanelSide[] = ["right", "left"];

/** What the layout is measured as, in CSS px. */
export interface LayoutMetrics {
  /** The middle row's width. */
  row: number;
  /** The row's width that is neither the canvas nor a panel: the rail and margins. */
  fixed: number;
  /** Each panel's width as drawn (0 when closed); for a panel never resized, its default. */
  drawn: Record<PanelSide, number>;
}

export interface PanelLayout {
  /** Whether the panels dock beside the canvas and can be resized. */
  docked: boolean;
  /** The width to draw each panel at; `null`: the style sheet's. */
  widths: Record<PanelSide, number | null>;
  /** Each open panel's width as drawn, the handle's value. */
  values: Record<PanelSide, number>;
  /** The widest each panel may be dragged to, given the other's width. */
  max: Record<PanelSide, number>;
}

const LIMIT_MAX = { left: PANEL_LIMITS.left.max, right: PANEL_LIMITS.right.max };

/** The panels' layout for the stored `panels` in a row measured as `metrics` (`null`
 * before it is measured: the stored widths within their limits). */
export function panelLayout(
  panels: Record<PanelSide, PanelPreference>,
  metrics: LayoutMetrics | null,
): PanelLayout {
  const stored = (side: PanelSide) => (panels[side].open ? panels[side].width : null);
  if (metrics === null) {
    const widths = { left: stored("left"), right: stored("right") };
    return {
      docked: true,
      widths,
      values: { left: widths.left ?? 0, right: widths.right ?? 0 },
      max: LIMIT_MAX,
    };
  }
  if (metrics.row < OVERLAY_BELOW) {
    return {
      docked: false,
      widths: { left: null, right: null },
      values: metrics.drawn,
      max: LIMIT_MAX,
    };
  }
  const space = metrics.row - metrics.fixed - CANVAS_MIN;
  const values: Record<PanelSide, number> = {
    left: panels.left.open ? (stored("left") ?? metrics.drawn.left) : 0,
    right: panels.right.open ? (stored("right") ?? metrics.drawn.right) : 0,
  };
  // A stored width that no longer fits is shown smaller (and kept), the right one first.
  let excess = values.left + values.right - space;
  for (const side of SHRINK_ORDER) {
    if (excess <= 0 || stored(side) === null) continue;
    const shrink = Math.max(0, Math.min(excess, values[side] - PANEL_LIMITS[side].min));
    values[side] -= shrink;
    excess -= shrink;
  }
  const widest = (side: PanelSide, other: PanelSide) => {
    const { min, max } = PANEL_LIMITS[side];
    return Math.max(min, Math.min(max, space - values[other]));
  };
  return {
    docked: true,
    widths: {
      left: stored("left") === null ? null : values.left,
      right: stored("right") === null ? null : values.right,
    },
    values,
    max: { left: widest("left", "right"), right: widest("right", "left") },
  };
}

/** Measures the middle row `row`, whose canvas host is `canvas` and whose open panels are
 * `panels`. */
export function measureLayout(
  row: HTMLElement,
  canvas: HTMLElement,
  panels: Record<PanelSide, HTMLElement | null>,
): LayoutMetrics {
  const width = (element: HTMLElement | null) =>
    element === null ? 0 : element.getBoundingClientRect().width;
  const rowWidth = width(row);
  const drawn = { left: width(panels.left), right: width(panels.right) };
  return {
    row: rowWidth,
    fixed: Math.max(0, rowWidth - width(canvas) - drawn.left - drawn.right),
    drawn,
  };
}

/** Whether two measurements are the same to the CSS px. */
export function sameMetrics(a: LayoutMetrics | null, b: LayoutMetrics): boolean {
  if (a === null) return false;
  const near = (x: number, y: number) => Math.abs(x - y) < 0.5;
  return (
    near(a.row, b.row) &&
    near(a.fixed, b.fixed) &&
    near(a.drawn.left, b.drawn.left) &&
    near(a.drawn.right, b.drawn.right)
  );
}
