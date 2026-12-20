// Slider (SPEC-EDT-010 FR-32; SPEC-IMG-001 section 8): arrow keys step, `Shift` with the
// arrows and Page Up and Down step by a tenth of the range (a multiple of the step, at least
// one), End goes to the maximum. Home goes to the reset value when one is given, and to the
// minimum otherwise; a double-click on the thumb also resets. `Escape`, during a pointer drag
// or on the focused thumb, and a cancelled pointer call the cancel callback, and the rest of
// that press changes nothing. The value is shown formatted for the locale, or read as the
// value text when one is given.

import { type KeyboardEvent, type MouseEvent, useLayoutEffect, useRef } from "react";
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

/** What ended a change: a pointer's release, or a key step. */
export type SliderChangeSource = "pointer" | "keyboard";

export interface SliderProps extends Omit<
  AriaSliderProps<number>,
  "className" | "style" | "children" | "onChangeEnd"
> {
  /** The visible label and accessible name; from the catalog. */
  label: string;
  /** Draws neither the label nor the value, as beside a number field for the same value. */
  labelHidden?: boolean;
  /** Where `Home` and a double-click on the thumb go; absent: `Home` goes to the minimum. */
  resetValue?: number;
  /** Called instead of changing the value when the slider is reset to `resetValue`. */
  onReset?: () => void;
  /** Called on `Escape` and on a cancelled pointer; later moves of that press do nothing. */
  onCancel?: () => void;
  /** The value read by assistive technology (`aria-valuetext`); absent: the shown value. */
  valueText?: string;
  /** The ID of an element that describes the slider. */
  describedBy?: string;
  /** A change ended, by a pointer's release or by a key step. */
  onChangeEnd?: (value: number, source: SliderChangeSource) => void;
}

export function Slider({
  label,
  labelHidden = false,
  resetValue,
  onReset,
  onCancel,
  valueText,
  describedBy,
  onChange,
  onChangeEnd,
  ...props
}: SliderProps) {
  const input = useRef<HTMLInputElement>(null);
  // A press of the pointer on the slider, until its change ends; and whether it was cancelled.
  const press = useRef({ pointer: false, cancelled: false });

  // The value text and the description are set on the thumb's input after every render,
  // since React Aria writes its own formatted value there.
  useLayoutEffect(() => {
    const element = input.current;
    if (element === null) return;
    if (valueText !== undefined) element.setAttribute("aria-valuetext", valueText);
    const ids = (element.getAttribute("aria-describedby") ?? "").split(" ").filter(Boolean);
    if (describedBy !== undefined && !ids.includes(describedBy)) {
      element.setAttribute("aria-describedby", [...ids, describedBy].join(" "));
    } else if (ids.length === 0) {
      element.removeAttribute("aria-describedby");
    }
  });

  const reset = () => {
    if (resetValue === undefined) return;
    if (onReset !== undefined) onReset();
    else onChange?.(resetValue);
  };

  const cancel = () => {
    press.current.cancelled = true;
    onCancel?.();
  };

  const onPointerDownCapture = () => {
    press.current = { pointer: true, cancelled: false };
    const onKey = (event: globalThis.KeyboardEvent) => {
      if (event.key !== "Escape" || press.current.cancelled) return;
      event.preventDefault();
      event.stopPropagation();
      cancel();
    };
    const onPointerCancel = () => {
      if (!press.current.cancelled) cancel();
    };
    const done = () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("pointercancel", onPointerCancel);
      window.removeEventListener("pointerup", done);
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("pointercancel", onPointerCancel);
    window.addEventListener("pointerup", done);
  };

  const onKeyDownCapture = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      if (onCancel === undefined) return;
      event.preventDefault();
      event.stopPropagation();
      cancel();
      return;
    }
    press.current = { pointer: false, cancelled: false };
    if (event.key === "Home" && resetValue !== undefined) {
      // React Aria would go to the minimum; the reset value replaces it.
      event.preventDefault();
      event.stopPropagation();
      if (props.isDisabled !== true) reset();
    }
  };

  const onDoubleClick = (event: MouseEvent) => {
    if (props.isDisabled === true || !(event.target instanceof Element)) return;
    if (event.target.closest(`.${cx(styles.thumb)}`) !== null) reset();
  };

  return (
    // The box only listens; it takes no space of its own (`display: contents`).
    // eslint-disable-next-line jsx-a11y/no-static-element-interactions
    <div
      className={cx(styles.sliderBox)}
      onPointerDownCapture={onPointerDownCapture}
      onKeyDownCapture={onKeyDownCapture}
      onDoubleClick={onDoubleClick}
    >
      <AriaSlider
        {...props}
        onChange={(value) => {
          if (!press.current.cancelled) onChange?.(value);
        }}
        onChangeEnd={(value) => {
          const { pointer, cancelled } = press.current;
          press.current = { pointer: false, cancelled: false };
          if (!cancelled) onChangeEnd?.(value, pointer ? "pointer" : "keyboard");
        }}
        className={cx(styles.field)}
      >
        {labelHidden ? (
          <Label className={cx(styles.visuallyHidden)}>{label}</Label>
        ) : (
          <div className={cx(styles.labelRow)}>
            <Label className={cx(styles.label)}>{label}</Label>
            <SliderOutput className={cx(styles.output)} />
          </div>
        )}
        <SliderTrack className={cx(styles.track)}>
          <SliderThumb className={cx(styles.thumb)} inputRef={input} />
        </SliderTrack>
      </AriaSlider>
    </div>
  );
}
