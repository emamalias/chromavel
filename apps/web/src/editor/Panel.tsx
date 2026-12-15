// An editor side panel (SPEC-EDT-010 FR-9, FR-10): a complementary region with a heading
// and, until its milestone gives it content, an empty state. When a panel closes with
// focus inside it, focus moves to the canvas host (TR-5).

import { cx, Region } from "@chromavel/ui";
import { useEffectEvent, useLayoutEffect, useRef } from "react";

import { RegionBoundary } from "../app/RegionBoundary";
import styles from "./Editor.module.css";

export interface PanelProps {
  side: "left" | "right";
  title: string;
  empty: string;
  /** Called after the panel closed while it had focus. */
  onFocusLost: () => void;
}

export function Panel({ side, title, empty, onFocusLost }: PanelProps) {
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
      className={cx(styles.panel, side === "left" ? styles.left : styles.right)}
    >
      <RegionBoundary>
        <h2 className={styles.panelTitle}>{title}</h2>
        <p className={styles.empty}>{empty}</p>
      </RegionBoundary>
    </Region>
  );
}
