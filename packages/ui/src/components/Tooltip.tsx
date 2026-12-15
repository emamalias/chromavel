// Tooltip (SPEC-EDT-010 FR-32): appears on hover and on keyboard focus, closes with Escape.
// It supplements a control's accessible name; it never holds the only copy of information.

import {
  Tooltip as AriaTooltip,
  type TooltipProps as AriaTooltipProps,
  TooltipTrigger as AriaTooltipTrigger,
  type TooltipTriggerComponentProps,
} from "react-aria-components";

import { cx } from "./cx";
import styles from "./Overlay.module.css";

/** Wraps the trigger and its Tooltip; opens after a short hover delay, at once on focus. */
export function TooltipTrigger(props: TooltipTriggerComponentProps) {
  return <AriaTooltipTrigger delay={600} closeDelay={100} {...props} />;
}

export interface TooltipProps extends Omit<AriaTooltipProps, "className" | "style"> {
  children: string;
}

export function Tooltip(props: TooltipProps) {
  return <AriaTooltip offset={6} {...props} className={cx(styles.tooltip)} />;
}
