// ColorField (SPEC-EDT-006 FR-22 – FR-26): a swatch over a checkerboard and the color's hex
// code. Pressing the swatch opens a picker: an area for saturation and brightness, a hue
// slider, an opacity slider when transparency is allowed, the hex field and the recent
// colors. A drag in the area or on a slider is one continuous edit, committed on release and
// cancelled by Escape; from the keyboard a run of steps is one edit that ends 500 ms after
// the last step, as in NumberField. A typed hex code or a recent color is one change.
// Every string comes from the caller.

import { useEffect, useId, useRef, useState } from "react";
import {
  Button,
  type Color,
  ColorArea,
  ColorSlider,
  ColorThumb,
  Dialog,
  DialogTrigger,
  Label,
  parseColor,
  SliderTrack,
} from "react-aria-components";

import { formatHex, parseHex, type Rgba, sameColor } from "./color";
import { cx } from "./cx";
import styles from "./Field.module.css";
import { INVALID_MESSAGE_MS, STEP_BURST_MS } from "./NumberField";
import { Popover } from "./Popover";

/** The accessible names of the picker's parts; from the catalog. */
export interface ColorFieldLabels {
  /** The hex field. */
  hex: string;
  /** The saturation and brightness area. */
  area: string;
  hue: string;
  /** The opacity slider. */
  alpha: string;
  /** The list of recent colors. */
  recent: string;
}

export interface ColorFieldProps {
  /** The visible label; from the catalog. */
  label: string;
  /** The accessible name of the field and the picker; defaults to the label. */
  accessibleName?: string;
  /** The swatch button's name for a hex code, or for `null` when mixed; without a value it
   * is `accessibleName`. */
  swatchName?: (hex: string | null) => string;
  labels: ColorFieldLabels;
  /** The color; `null` for none (the field is disabled unless mixed). */
  value: Rgba | null;
  /** Whether the color may be transparent: shows the opacity slider. */
  allowAlpha?: boolean;
  isDisabled?: boolean;
  /** The colors differ (FR-22): a divided swatch and `mixedLabel`. */
  isMixed?: boolean;
  mixedLabel?: string;
  /** Shown under the field when a typed code is not accepted (FR-21). */
  invalidMessage?: string;
  onInvalid?: () => void;
  /** A typed hex code or a recent color. */
  onChange?: (value: Rgba) => void;
  /** A continuous edit in the picker starts, changes and ends. */
  onEditStart?: () => void;
  onEditChange?: (value: Rgba) => void;
  onEditEnd?: (cancelled: boolean) => void;
  /** The recent colors, newest first (FR-26). */
  recentColors?: readonly Rgba[];
}

const WHITE: Rgba = [1, 1, 1, 1];

/** `rgb(r g b / a)` with 8-bit components. */
function cssColor(rgba: Rgba): string {
  const [r, g, b] = rgba.slice(0, 3).map((component) => String(Math.round(component * 255)));
  return `rgb(${r ?? "0"} ${g ?? "0"} ${b ?? "0"} / ${String(rgba[3])})`;
}

function toColor(rgba: Rgba): Color {
  const [r, g, b] = rgba.slice(0, 3).map((component) => String(Math.round(component * 255)));
  return parseColor(`rgba(${r ?? "0"}, ${g ?? "0"}, ${b ?? "0"}, ${String(rgba[3])})`).toFormat(
    "hsb",
  );
}

function toRgba(color: Color): Rgba {
  const rgb = color.toFormat("rgb");
  const channel = (name: "red" | "green" | "blue") => Math.round(rgb.getChannelValue(name)) / 255;
  return [
    channel("red"),
    channel("green"),
    channel("blue"),
    Math.round(rgb.getChannelValue("alpha") * 255) / 255,
  ];
}

function swatchStyle(rgba: Rgba | null): React.CSSProperties | undefined {
  if (rgba === null) {
    return undefined;
  }
  return { "--swatch-color": cssColor(rgba) } as React.CSSProperties;
}

interface HexInputProps {
  label: string;
  value: Rgba | null;
  placeholder?: string | undefined;
  isDisabled: boolean;
  describedBy?: string | undefined;
  isInvalid: boolean;
  onCommit: (text: string) => void;
  onDraft: () => void;
}

/** The hex code as text: committed by Enter or blur, discarded by Escape (FR-23). */
function HexInput({
  label,
  value,
  placeholder,
  isDisabled,
  describedBy,
  isInvalid,
  onCommit,
  onDraft,
}: HexInputProps) {
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    if (draft !== null) {
      setDraft(null);
      onCommit(draft);
    }
  };
  return (
    <input
      className={cx(styles.input, styles.hexInput)}
      type="text"
      autoComplete="off"
      spellCheck={false}
      aria-label={label}
      aria-invalid={isInvalid || undefined}
      aria-describedby={describedBy}
      disabled={isDisabled}
      placeholder={placeholder}
      value={draft ?? (value === null ? "" : formatHex(value))}
      onChange={(event) => {
        onDraft();
        setDraft(event.target.value);
      }}
      onFocus={(event) => {
        event.currentTarget.select();
      }}
      onBlur={commit}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          event.preventDefault();
          commit();
        } else if (event.key === "Escape" && draft !== null) {
          event.preventDefault();
          event.stopPropagation();
          setDraft(null);
        }
      }}
    />
  );
}

export function ColorField({
  label,
  accessibleName,
  swatchName,
  labels,
  value,
  allowAlpha = false,
  isDisabled = false,
  isMixed = false,
  mixedLabel,
  invalidMessage,
  onInvalid,
  onChange,
  onEditStart,
  onEditChange,
  onEditEnd,
  recentColors = [],
}: ColorFieldProps) {
  const id = useId();
  const labelId = `${id}-label`;
  const messageId = `${id}-message`;
  const name = accessibleName ?? label;
  const disabled = isDisabled || (value === null && !isMixed);
  const [live, setLive] = useState<Color | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const editing = useRef(false);
  const dragging = useRef(false);
  const ignoreDrag = useRef(false);
  const burst = useRef<ReturnType<typeof setTimeout> | null>(null);
  const messageTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const callbacks = useRef({ onEditEnd });
  useEffect(() => {
    callbacks.current = { onEditEnd };
  });

  const shown = live !== null ? toRgba(live) : isMixed ? null : value;
  const pickerColor = live ?? toColor(isMixed || value === null ? WHITE : value);
  const hex = shown === null ? null : formatHex(shown);
  // A color, or "mixed"; a field without a value is named for its parameter alone.
  const swatchLabel =
    hex === null && !isMixed
      ? name
      : (swatchName ?? ((code) => `${name}, ${code ?? mixedLabel ?? ""}`))(hex);

  const clearBurst = () => {
    if (burst.current !== null) {
      clearTimeout(burst.current);
      burst.current = null;
    }
  };

  const endEdit = (cancelled: boolean) => {
    clearBurst();
    if (!editing.current) {
      return;
    }
    editing.current = false;
    setLive(null);
    onEditEnd?.(cancelled);
  };

  useEffect(
    () => () => {
      if (burst.current !== null) {
        clearTimeout(burst.current);
      }
      if (messageTimer.current !== null) {
        clearTimeout(messageTimer.current);
      }
      if (editing.current) {
        callbacks.current.onEditEnd?.(false);
      }
    },
    [],
  );

  // Escape during a drag cancels it (FR-24); the popover stays open.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && dragging.current && editing.current) {
        event.preventDefault();
        event.stopPropagation();
        ignoreDrag.current = true;
        endEdit(true);
      }
    };
    const onUp = () => {
      // After the picker's own handlers, which end the drag.
      setTimeout(() => {
        dragging.current = false;
        ignoreDrag.current = false;
      }, 0);
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
    };
  });

  const pickerChange = (color: Color) => {
    if (ignoreDrag.current) {
      return;
    }
    if (!editing.current) {
      editing.current = true;
      onEditStart?.();
    }
    setLive(color);
    onEditChange?.(toRgba(color));
    if (!dragging.current) {
      clearBurst();
    }
  };

  const pickerChangeEnd = () => {
    if (!editing.current) {
      return;
    }
    if (dragging.current) {
      endEdit(false);
    } else {
      clearBurst();
      burst.current = setTimeout(() => {
        endEdit(false);
      }, STEP_BURST_MS);
    }
  };

  const clearMessage = () => {
    if (messageTimer.current !== null) {
      clearTimeout(messageTimer.current);
      messageTimer.current = null;
    }
    setMessage(null);
  };

  const commitHex = (text: string) => {
    if (text.trim() === "" && isMixed) {
      return;
    }
    const color = parseHex(text);
    if (color === null || (!allowAlpha && color[3] < 1)) {
      if (invalidMessage !== undefined) {
        setMessage(invalidMessage);
        if (messageTimer.current !== null) {
          clearTimeout(messageTimer.current);
        }
        messageTimer.current = setTimeout(() => {
          setMessage(null);
        }, INVALID_MESSAGE_MS);
      }
      onInvalid?.();
      return;
    }
    if (!isMixed && value !== null && sameColor(color, value)) {
      return;
    }
    onChange?.(color);
  };

  const hexInput = (
    <HexInput
      label={labels.hex}
      value={shown}
      placeholder={isMixed ? mixedLabel : undefined}
      isDisabled={disabled}
      isInvalid={message !== null}
      describedBy={message !== null ? messageId : undefined}
      onCommit={commitHex}
      onDraft={() => {
        clearMessage();
        endEdit(false);
      }}
    />
  );

  return (
    <div className={cx(styles.field)} data-disabled={disabled || undefined}>
      <span id={labelId} className={cx(styles.label)}>
        {label}
      </span>
      <div
        role="group"
        aria-labelledby={labelId}
        className={cx(styles.control)}
        data-invalid={message !== null || undefined}
        data-disabled={disabled || undefined}
      >
        <DialogTrigger
          onOpenChange={(open) => {
            if (!open) {
              endEdit(false);
            }
          }}
        >
          <Button
            className={cx(styles.swatchButton)}
            aria-label={swatchLabel}
            isDisabled={disabled}
          >
            <span
              className={cx(styles.swatch, shown === null && isMixed && styles.swatchMixed)}
              style={swatchStyle(shown)}
            />
          </Button>
          <Popover placement="bottom start">
            <Dialog aria-label={name} className={cx(styles.picker)}>
              <div
                className={cx(styles.pickerControls)}
                onPointerDownCapture={() => {
                  dragging.current = true;
                }}
              >
                <ColorArea
                  aria-label={labels.area}
                  colorSpace="hsb"
                  xChannel="saturation"
                  yChannel="brightness"
                  value={pickerColor}
                  onChange={pickerChange}
                  onChangeEnd={pickerChangeEnd}
                  className={cx(styles.colorArea)}
                >
                  <ColorThumb className={cx(styles.colorThumb)} />
                </ColorArea>
                <ColorSlider
                  channel="hue"
                  colorSpace="hsb"
                  value={pickerColor}
                  onChange={pickerChange}
                  onChangeEnd={pickerChangeEnd}
                  className={cx(styles.colorSlider)}
                >
                  <Label className={cx(styles.visuallyHidden)}>{labels.hue}</Label>
                  <SliderTrack className={cx(styles.colorTrack)}>
                    <ColorThumb className={cx(styles.colorThumb)} />
                  </SliderTrack>
                </ColorSlider>
                {allowAlpha && (
                  <ColorSlider
                    channel="alpha"
                    colorSpace="hsb"
                    value={pickerColor}
                    onChange={pickerChange}
                    onChangeEnd={pickerChangeEnd}
                    className={cx(styles.colorSlider)}
                  >
                    <Label className={cx(styles.visuallyHidden)}>{labels.alpha}</Label>
                    <SliderTrack className={cx(styles.colorTrack, styles.checkerboard)}>
                      <ColorThumb className={cx(styles.colorThumb)} />
                    </SliderTrack>
                  </ColorSlider>
                )}
              </div>
              <div className={cx(styles.control)}>{hexInput}</div>
              {recentColors.length > 0 && (
                <ul aria-label={labels.recent} className={cx(styles.recentColors)}>
                  {recentColors.map((color) => {
                    const code = formatHex(color);
                    return (
                      <li key={code}>
                        <Button
                          className={cx(styles.swatchButton)}
                          aria-label={code}
                          onPress={() => onChange?.(color)}
                        >
                          <span className={cx(styles.swatch)} style={swatchStyle(color)} />
                        </Button>
                      </li>
                    );
                  })}
                </ul>
              )}
            </Dialog>
          </Popover>
        </DialogTrigger>
        {hexInput}
      </div>
      {message !== null && (
        <div id={messageId} className={cx(styles.error)}>
          {message}
        </div>
      )}
    </div>
  );
}
