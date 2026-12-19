// Button and IconButton (SPEC-EDT-010 FR-32). IconButton shows only its icon; its label
// is the accessible name and appears as a tooltip on hover and keyboard focus. With
// `unavailableReason` (SPEC-EDT-007 FR-25) an icon button that cannot be used now stays
// focusable, is exposed as disabled, and gives the reason as its description and tooltip.

import type { LucideIcon } from "lucide-react";
import { useId } from "react";
import { Button as AriaButton, type ButtonProps as AriaButtonProps } from "react-aria-components";

import styles from "./Button.module.css";
import { cx } from "./cx";
import { Tooltip, TooltipTrigger } from "./Tooltip";

/** `danger` is a secondary button for an action that destroys data, such as "Delete". */
export type ButtonVariant = "primary" | "secondary" | "quiet" | "danger";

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
  /** Shown after the label in the tooltip, such as the shortcut "Alt+A". */
  shortcut?: string;
  /**
   * Why the button cannot be used now; from the message catalog. With it, the button stays
   * focusable with `aria-disabled`, the reason is its description and is shown in its
   * tooltip, and a press calls `onUnavailablePress` instead of `onPress`.
   */
  unavailableReason?: string;
  onUnavailablePress?: () => void;
}

export function IconButton({
  label,
  icon: Icon,
  variant = "quiet",
  shortcut,
  unavailableReason,
  onUnavailablePress,
  onPress,
  ...props
}: IconButtonProps) {
  const reasonId = useId();
  const unavailable = unavailableReason !== undefined && unavailableReason !== "";
  const title = shortcut === undefined ? label : `${label} (${shortcut})`;
  return (
    <TooltipTrigger>
      <AriaButton
        {...props}
        aria-label={label}
        {...(unavailable
          ? {
              "aria-disabled": true,
              "aria-describedby": reasonId,
              onPress: () => onUnavailablePress?.(),
            }
          : onPress === undefined
            ? {}
            : { onPress })}
        className={cx(styles.button, styles[variant], styles.icon)}
      >
        <Icon aria-hidden size="1em" />
        {unavailable && (
          <span id={reasonId} hidden>
            {unavailableReason}
          </span>
        )}
      </AriaButton>
      <Tooltip>{unavailable ? `${title}\n${unavailableReason}` : title}</Tooltip>
    </TooltipTrigger>
  );
}
