// Button and IconButton (SPEC-EDT-010 FR-32). IconButton shows only its icon; its label
// is the accessible name and appears as a tooltip on hover and keyboard focus.

import type { LucideIcon } from "lucide-react";
import { Button as AriaButton, type ButtonProps as AriaButtonProps } from "react-aria-components";

import styles from "./Button.module.css";
import { cx } from "./cx";
import { Tooltip, TooltipTrigger } from "./Tooltip";

export type ButtonVariant = "primary" | "secondary" | "quiet";

export interface ButtonProps extends Omit<AriaButtonProps, "className" | "style"> {
  /** `secondary` by default; one `primary` per view. */
  variant?: ButtonVariant;
}

export function Button({ variant = "secondary", ...props }: ButtonProps) {
  return <AriaButton {...props} className={cx(styles.button, styles[variant])} />;
}

export interface IconButtonProps extends Omit<ButtonProps, "children" | "aria-label"> {
  /** The accessible name, also shown as the tooltip; from the message catalog. */
  label: string;
  icon: LucideIcon;
}

export function IconButton({ label, icon: Icon, variant = "quiet", ...props }: IconButtonProps) {
  return (
    <TooltipTrigger>
      <AriaButton
        {...props}
        aria-label={label}
        className={cx(styles.button, styles[variant], styles.icon)}
      >
        <Icon aria-hidden size="1em" />
      </AriaButton>
      <Tooltip>{label}</Tooltip>
    </TooltipTrigger>
  );
}
