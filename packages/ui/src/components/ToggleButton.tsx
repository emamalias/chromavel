// ToggleButton (SPEC-EDT-010 FR-32): a button with an on and off state (`aria-pressed`).
// With `icon`, it shows only the icon and its label as a tooltip, like IconButton.

import type { LucideIcon } from "lucide-react";
import {
  ToggleButton as AriaToggleButton,
  type ToggleButtonProps as AriaToggleButtonProps,
} from "react-aria-components";

import styles from "./Button.module.css";
import { cx } from "./cx";
import { Tooltip, TooltipTrigger } from "./Tooltip";

export interface ToggleButtonProps extends Omit<
  AriaToggleButtonProps,
  "className" | "style" | "children" | "aria-label"
> {
  /** The visible text, or with `icon` the accessible name and tooltip; from the catalog. */
  label: string;
  icon?: LucideIcon;
}

export function ToggleButton({ label, icon: Icon, ...props }: ToggleButtonProps) {
  if (Icon === undefined) {
    return (
      <AriaToggleButton {...props} className={cx(styles.button, styles.secondary)}>
        {label}
      </AriaToggleButton>
    );
  }
  return (
    <TooltipTrigger>
      <AriaToggleButton
        {...props}
        aria-label={label}
        className={cx(styles.button, styles.quiet, styles.icon)}
      >
        <Icon aria-hidden size="1em" />
      </AriaToggleButton>
      <Tooltip>{label}</Tooltip>
    </TooltipTrigger>
  );
}
