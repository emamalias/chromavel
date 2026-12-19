// A docked panel's resize handle (SPEC-EDT-006 FR-36 – FR-38, section 8): a focusable
// vertical separator on the panel's edge toward the canvas, named for its panel, with the
// panel's width as its value. Dragging changes the width live; the arrow keys change it by
// 16 CSS px, the one pointing toward the canvas widening; `Home` and `End` go to the
// limits; a double-click or `Enter` returns the panel to its default width.

import { cx } from "@chromavel/ui";
import { type KeyboardEvent, type PointerEvent, useRef, useState } from "react";

import type { PanelSide } from "../stores/preferences";
import styles from "./Editor.module.css";
import { RESIZE_STEP } from "./panel-layout";

export interface ResizeHandleProps {
  side: PanelSide;
  /** "Resize Layers panel", from the catalog. */
  label: string;
  /** The panel's width as drawn, in CSS px. */
  value: number;
  min: number;
  max: number;
  /** A new width for the panel, within `min` – `max`. */
  onChange: (width: number) => void;
  /** Returns the panel to its default width. */
  onReset: () => void;
}

/** +1 when a move toward the inline end widens the panel of `side` in `element`'s
 * direction, else −1. */
function widening(side: PanelSide, element: Element): number {
  const rtl = getComputedStyle(element).direction === "rtl";
  return (side === "left") !== rtl ? 1 : -1;
}

export function ResizeHandle({
  side,
  label,
  value,
  min,
  max,
  onChange,
  onReset,
}: ResizeHandleProps) {
  const drag = useRef<{ pointer: number; x: number; width: number; sign: number } | null>(null);
  const [dragging, setDragging] = useState(false);
  const clamp = (width: number) => Math.min(max, Math.max(min, Math.round(width)));

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    event.preventDefault();
    const element = event.currentTarget;
    element.focus();
    try {
      element.setPointerCapture(event.pointerId);
    } catch {
      // A pointer that is already gone: the drag ends with it.
    }
    drag.current = {
      pointer: event.pointerId,
      x: event.clientX,
      width: value,
      sign: widening(side, element),
    };
    setDragging(true);
  };
  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const current = drag.current;
    if (current?.pointer !== event.pointerId) return;
    const width = clamp(current.width + current.sign * (event.clientX - current.x));
    if (width !== value) onChange(width);
  };
  const endDrag = (event: PointerEvent<HTMLDivElement>) => {
    if (drag.current?.pointer !== event.pointerId) return;
    drag.current = null;
    setDragging(false);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    let width: number | null = null;
    switch (event.key) {
      case "ArrowLeft":
      case "ArrowRight": {
        const toward = event.key === "ArrowRight" ? 1 : -1;
        width = value + toward * widening(side, event.currentTarget) * RESIZE_STEP;
        break;
      }
      case "Home":
        width = min;
        break;
      case "End":
        width = max;
        break;
      case "Enter":
        event.preventDefault();
        onReset();
        return;
      default:
        return;
    }
    event.preventDefault();
    const clamped = clamp(width);
    if (clamped !== value) onChange(clamped);
  };

  return (
    // A focusable separator is a widget (WAI-ARIA 1.2, "separator"), which the rule does
    // not know.
    // eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={Math.round(value)}
      aria-valuemin={min}
      aria-valuemax={max}
      // eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- see above
      tabIndex={0}
      data-dragging={dragging || undefined}
      className={cx(styles.resizeHandle, side === "left" ? styles.resizeLeft : styles.resizeRight)}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
      onLostPointerCapture={endDrag}
      onDoubleClick={onReset}
      onKeyDown={onKeyDown}
    />
  );
}
