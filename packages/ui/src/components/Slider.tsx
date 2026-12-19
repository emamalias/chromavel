// Slider (SPEC-EDT-010 FR-32): arrow keys step, Page Up and Down step by a tenth, Home and
// End go to the limits. The value is shown formatted for the locale.

import {
  Label,
  Slider as AriaSlider,
  SliderOutput,
  type SliderProps as AriaSliderProps,
  SliderThumb,
  SliderTrack,
} from "react-aria-components";

import { cx } from "./cx";
import styles from "./Field.module.css";

export interface SliderProps extends Omit<
  AriaSliderProps<number>,
  "className" | "style" | "children"
> {
  /** The visible label and accessible name; from the catalog. */
  label: string;
  /** Draws neither the label nor the value, as beside a number field for the same value. */
  labelHidden?: boolean;
}

export function Slider({ label, labelHidden = false, ...props }: SliderProps) {
  return (
    <AriaSlider {...props} className={cx(styles.field)}>
      {labelHidden ? (
        <Label className={cx(styles.visuallyHidden)}>{label}</Label>
      ) : (
        <div className={cx(styles.labelRow)}>
          <Label className={cx(styles.label)}>{label}</Label>
          <SliderOutput className={cx(styles.output)} />
        </div>
      )}
      <SliderTrack className={cx(styles.track)}>
        <SliderThumb className={cx(styles.thumb)} />
      </SliderTrack>
    </AriaSlider>
  );
}
