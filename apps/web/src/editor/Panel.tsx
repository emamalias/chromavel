// An editor side panel (SPEC-EDT-010 FR-9, FR-10): a complementary region with a heading
// and its content, or, until its milestone gives it content, an empty state. When a panel closes with
// focus inside it, focus moves to the canvas host (TR-5).

import { cx, Region } from "@chromavel/ui";
import { type ReactNode, useEffectEvent, useLayoutEffect, useRef } from "react";

import { RegionBoundary } from "../app/RegionBoundary";
import styles from "./Editor.module.css";

export interface PanelProps {
  side: "left" | "right";
  title: string;
  /** Shown when there is no content. */
  empty: string;
  /** The panel's content, which fills the space below the heading. */
  children?: ReactNode;
  /** Called after the panel closed while it had focus. */
  onFocusLost: () => void;
  /** The width the user resized it to, in CSS px; `null`: the default (SPEC-EDT-006 FR-37). */
  width?: number | null;
  /** Its resize handle, last in the panel (SPEC-EDT-006 FR-36). */
  handle?: ReactNode;
}

export function Panel({
  side,
  title,
  empty,
  children,
  onFocusLost,
  width = null,
  handle,
}: PanelProps) {
  const ref = useRef<HTMLElement>(null);
  const focusLost = useEffectEvent(onFocusLost);
  useLayoutEffect(() => {
    const element = ref.current;
    return () => {
      // Runs before the panel leaves the document, while it still holds focus.
      if (element?.contains(document.activeElement) === true) {
        setTimeout(focusLost);
      }
    };
  }, []);
  return (
    <Region
      ref={ref}
      role="complementary"
      label={title}
      style={width === null ? undefined : { inlineSize: width }}
      className={cx(
        styles.panel,
        side === "left" ? styles.left : styles.right,
        children !== undefined && styles.filled,
      )}
    >
      <RegionBoundary>
        <h2 className={styles.panelTitle}>{title}</h2>
        {children ?? <p className={styles.empty}>{empty}</p>}
      </RegionBoundary>
      {handle}
    </Region>
  );
}
