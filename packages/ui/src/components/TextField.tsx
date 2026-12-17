// TextField (SPEC-EDT-010 FR-32): a labeled single-line text input. With `hideLabel` the
// label names the field for assistive technology only, for compact places such as the
// status bar's zoom field (SPEC-EDT-001 section 8).

import {
  Input,
  Label,
  TextField as AriaTextField,
  type TextFieldProps as AriaTextFieldProps,
} from "react-aria-components";

import { cx } from "./cx";
import styles from "./Field.module.css";

export interface TextFieldProps extends Omit<
  AriaTextFieldProps,
  "className" | "style" | "children"
> {
  /** The label and accessible name; from the catalog. */
  label: string;
  /** Keeps the label for assistive technology but does not show it. */
  hideLabel?: boolean;
  /** A narrow field one line of small text high, for toolbars and the status bar. */
  compact?: boolean;
}

export function TextField({ label, hideLabel = false, compact = false, ...props }: TextFieldProps) {
  return (
    <AriaTextField {...props} className={cx(styles.field, compact && styles.compact)}>
      <Label className={cx(hideLabel ? styles.visuallyHidden : styles.label)}>{label}</Label>
      <Input className={cx(styles.textInput)} />
    </AriaTextField>
  );
}
