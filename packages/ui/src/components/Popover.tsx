// Popover (SPEC-EDT-010 FR-32): a non-modal overlay anchored to its trigger. Escape and a
// click outside close it, and focus returns to the trigger. Menus and selects use it too.

import {
  Popover as AriaPopover,
  type PopoverProps as AriaPopoverProps,
} from "react-aria-components";

import { cx } from "./cx";
import styles from "./Overlay.module.css";

export type PopoverProps = Omit<AriaPopoverProps, "className" | "style">;

export function Popover(props: PopoverProps) {
  return <AriaPopover offset={4} {...props} className={cx(styles.popover)} />;
}
