// A keyboard key or combination (SPEC-EDT-008 FR-41, section 8): a `kbd` element that shows
// the combination as the platform writes it ("⇧⌘V", "Ctrl+Shift+V") and is read as words
// ("Control plus Shift plus V"), since screen readers do not read the symbols reliably.
// Both texts come from the caller's message catalog.

import { cx } from "./cx";
import styles from "./Kbd.module.css";

export interface KbdProps {
  /** The combination as shown. */
  label: string;
  /** The combination as read by assistive technology. */
  spoken: string;
}

export function Kbd({ label, spoken }: KbdProps) {
  return (
    <kbd className={cx(styles.kbd)}>
      <span aria-hidden="true">{label}</span>
      <span className={cx(styles.spoken)}>{spoken}</span>
    </kbd>
  );
}
