// Switch (SPEC-EDT-006 FR-16, FR-22): an on and off control with an indeterminate state
// for mixed values. ARIA's `switch` role has no mixed state, so it is React Aria Components'
// CheckboxField drawn as a switch: assistive technology announces "mixed" for the indeterminate
// state. Pressing it while indeterminate turns it on.

import { CheckboxButton, CheckboxField } from "react-aria-components";

import { cx } from "./cx";
import styles from "./Field.module.css";

export interface SwitchProps {
  /** The accessible name, and the visible label unless `labelHidden`; from the catalog. */
  label: string;
  /** Draws no visible label, as when the switch sits in a heading that names it. */
  labelHidden?: boolean;
  isSelected?: boolean;
  defaultSelected?: boolean;
  isIndeterminate?: boolean;
  isDisabled?: boolean;
  onChange?: (isSelected: boolean) => void;
}

export function Switch({
  label,
  labelHidden = false,
  isIndeterminate = false,
  onChange,
  ...props
}: SwitchProps) {
  return (
    <CheckboxField
      {...props}
      {...(labelHidden ? { "aria-label": label } : {})}
      isIndeterminate={isIndeterminate}
      onChange={(selected) => {
        onChange?.(isIndeterminate || selected);
      }}
      className={cx(styles.switchField)}
    >
      <CheckboxButton className={cx(styles.switch)}>
        <span className={cx(styles.switchTrack)} aria-hidden>
          <span className={cx(styles.switchThumb)} />
        </span>
        {!labelHidden && <span className={cx(styles.switchLabel)}>{label}</span>}
      </CheckboxButton>
    </CheckboxField>
  );
}
