// Toolbar (SPEC-EDT-010 section 5, "Menu bar pattern"): a labeled group of buttons that
// Tab enters once; Left and Right arrows move between its buttons. The menu bar is a
// toolbar of menu buttons. With `orientation="vertical"` (the tool rail, SPEC-EDT-003
// section 8) its buttons stack and Up and Down arrows move between them.

import {
  Toolbar as AriaToolbar,
  type ToolbarProps as AriaToolbarProps,
} from "react-aria-components";

import { cx } from "./cx";
import styles from "./Toolbar.module.css";

export interface ToolbarProps extends Omit<
  AriaToolbarProps,
  "className" | "style" | "aria-label" | "aria-labelledby"
> {
  /** The accessible name of the toolbar; from the catalog. */
  label: string;
}

export function Toolbar({ label, ...props }: ToolbarProps) {
  return <AriaToolbar {...props} aria-label={label} className={cx(styles.toolbar)} />;
}
