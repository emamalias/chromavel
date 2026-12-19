// ProgressBar (SPEC-EXP-001 section 7, TR-12): React Aria Components' progress bar in the
// design system, labeled, with a value text that says what is happening; determinate with
// a value from 0 to 100, or indeterminate while the amount of work is unknown.

import { Label, ProgressBar as AriaProgressBar } from "react-aria-components";

import { cx } from "./cx";
import styles from "./Field.module.css";

export interface ProgressBarProps {
  /** The visible label and accessible name; from the catalog. */
  label: string;
  /** What assistive technology reads as the value, such as "Rendering… 40%". */
  valueText: string;
  /** From 0 to 100; ignored while indeterminate. */
  value?: number;
  isIndeterminate?: boolean;
}

export function ProgressBar({ label, valueText, value = 0, isIndeterminate }: ProgressBarProps) {
  return (
    <AriaProgressBar
      value={value}
      valueLabel={valueText}
      {...(isIndeterminate === true && { isIndeterminate: true })}
      className={cx(styles.field)}
    >
      {({ percentage }) => (
        <>
          <div className={cx(styles.labelRow)}>
            <Label className={cx(styles.label)}>{label}</Label>
            <span className={cx(styles.output)}>{valueText}</span>
          </div>
          <div className={cx(styles.progressTrack)}>
            <div
              className={cx(
                isIndeterminate === true ? styles.progressIndeterminate : styles.progressFill,
              )}
              style={
                isIndeterminate === true ? undefined : { inlineSize: `${String(percentage ?? 0)}%` }
              }
            />
          </div>
        </>
      )}
    </AriaProgressBar>
  );
}
