// NumberField (SPEC-EDT-010 FR-32): typed values are parsed for the locale; arrow keys and
// the stepper buttons change the value by `step`, within `minValue` and `maxValue`.
// Dragging to scrub arrives with the properties panel (M3.8). The stepper buttons are named
// by React Aria in the active locale (SPEC-EDT-010 open question 6).

import { Minus, Plus } from "lucide-react";
import {
  Button,
  FieldError,
  Group,
  Input,
  Label,
  NumberField as AriaNumberField,
  type NumberFieldProps as AriaNumberFieldProps,
} from "react-aria-components";

import { cx } from "./cx";
import styles from "./Field.module.css";

export interface NumberFieldProps extends Omit<
  AriaNumberFieldProps,
  "className" | "style" | "children"
> {
  /** The visible label and accessible name; from the catalog. */
  label: string;
  /** Shown when the field is invalid; from the catalog. */
  errorMessage?: string;
}

export function NumberField({ label, errorMessage, ...props }: NumberFieldProps) {
  return (
    <AriaNumberField {...props} className={cx(styles.field)}>
      <Label className={cx(styles.label)}>{label}</Label>
      <Group className={cx(styles.control)}>
        <Input className={cx(styles.input)} />
        <Button slot="decrement" className={cx(styles.stepper)}>
          <Minus aria-hidden size="1em" />
        </Button>
        <Button slot="increment" className={cx(styles.stepper)}>
          <Plus aria-hidden size="1em" />
        </Button>
      </Group>
      {errorMessage !== undefined && (
        <FieldError className={cx(styles.error)}>{errorMessage}</FieldError>
      )}
    </AriaNumberField>
  );
}
