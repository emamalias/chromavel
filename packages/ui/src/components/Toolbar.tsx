// Toolbar (SPEC-EDT-010 section 5, "Menu bar pattern"): a labeled group of buttons that
// Tab enters once; Left and Right arrows move between its buttons. The menu bar is a
// toolbar of menu buttons. With `orientation="vertical"` (the tool rail, SPEC-EDT-003
// section 8) its buttons stack and Up and Down arrows move between them. Home and End go
// to its first and last enabled buttons (SPEC-EDT-007 section 8).

import { useEffect, useRef } from "react";
import {
  Separator as AriaSeparator,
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
  /** Lets the buttons wrap onto more rows when the toolbar is too narrow. */
  wrap?: boolean;
}

function focusEnd(toolbar: HTMLElement, event: KeyboardEvent) {
  if (event.key !== "Home" && event.key !== "End") return;
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  const buttons = Array.from(toolbar.querySelectorAll<HTMLElement>("button:not([disabled])"));
  const target = event.key === "Home" ? buttons[0] : buttons[buttons.length - 1];
  if (target === undefined) return;
  event.preventDefault();
  event.stopPropagation();
  target.focus();
}

export function Toolbar({ label, wrap = false, ...props }: ToolbarProps) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const toolbar = ref.current;
    if (toolbar === null) return;
    const onKeyDown = (event: KeyboardEvent) => {
      focusEnd(toolbar, event);
    };
    toolbar.addEventListener("keydown", onKeyDown);
    return () => {
      toolbar.removeEventListener("keydown", onKeyDown);
    };
  }, []);
  return (
    <AriaToolbar
      {...props}
      ref={ref}
      aria-label={label}
      className={cx(styles.toolbar, wrap && styles.wrap)}
    />
  );
}

/** A separator between groups of a toolbar's buttons. */
export function ToolbarSeparator() {
  return <AriaSeparator orientation="vertical" className={cx(styles.separator)} />;
}
