// ToggleButton (SPEC-EDT-010 FR-32): a button with an on and off state (`aria-pressed`).
// With `icon`, it shows only the icon and its label as a tooltip, like IconButton; with
// `icon` and `caption`, a rail item: the icon above a short visible caption, which starts
// the accessible name (WCAG 2.5.3). `tooltip` replaces an icon button's tooltip, or gives a
// rail item one, for a tooltip that adds the shortcut to the name.
// ToggleButtonGroup (SPEC-EXP-001 section 8) holds text toggle buttons of which at most one
// is pressed: one tab stop, with the arrow keys between its buttons.

import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import {
  type Key,
  ToggleButton as AriaToggleButton,
  ToggleButtonGroup as AriaToggleButtonGroup,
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
  /** With `icon`: a short visible caption under the icon, from the catalog. */
  caption?: string;
  /** With `icon`: the tooltip, if not the label (with `caption`: none by default); from the catalog. */
  tooltip?: string;
}

export function ToggleButton({ label, icon: Icon, caption, tooltip, ...props }: ToggleButtonProps) {
  if (Icon === undefined) {
    return (
      <AriaToggleButton {...props} className={cx(styles.button, styles.secondary)}>
        {label}
      </AriaToggleButton>
    );
  }
  if (caption !== undefined) {
    const item = (
      <AriaToggleButton {...props} aria-label={label} className={cx(styles.button, styles.rail)}>
        <span className={styles.railIcon}>
          <Icon aria-hidden size="1.25rem" />
        </span>
        <span aria-hidden className={styles.railCaption}>
          {caption}
        </span>
      </AriaToggleButton>
    );
    if (tooltip === undefined) return item;
    return (
      <TooltipTrigger>
        {item}
        <Tooltip>{tooltip}</Tooltip>
      </TooltipTrigger>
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
      <Tooltip>{tooltip ?? label}</Tooltip>
    </TooltipTrigger>
  );
}

export interface ToggleButtonGroupProps {
  /** The group's accessible name; from the catalog. */
  label: string;
  /** The pressed button's `id`; `null`: none is pressed. */
  selectedKey: Key | null;
  onChange: (key: Key) => void;
  isDisabled?: boolean;
  /** `ToggleButton`s with an `id` and a text `label`. */
  children: ReactNode;
}

export function ToggleButtonGroup({
  label,
  selectedKey,
  onChange,
  isDisabled,
  children,
}: ToggleButtonGroupProps) {
  return (
    <AriaToggleButtonGroup
      aria-label={label}
      selectionMode="single"
      selectedKeys={selectedKey === null ? [] : [selectedKey]}
      onSelectionChange={(keys) => {
        // A press on the pressed button would empty the selection: it stays pressed.
        const [key] = keys;
        if (key !== undefined) onChange(key);
      }}
      {...(isDisabled === true && { isDisabled: true })}
      className={cx(styles.toggleGroup)}
    >
      {children}
    </AriaToggleButtonGroup>
  );
}
