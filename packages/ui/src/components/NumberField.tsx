// NumberField (SPEC-EDT-010 FR-32, SPEC-EDT-006 FR-17 – FR-22): a spin button whose typed
// text is an expression (`120+16`), evaluated for the locale, clamped and rounded when it is
// committed by Enter or blur. The arrow keys step (Shift: ten steps, Alt: a tenth), and a run
// of steps is one continuous edit that ends 500 ms after the last step; dragging on the label
// scrubs. A mixed field shows its placeholder and can only be typed into. Invalid text
// changes nothing and shows a message tied to the field. Every string comes from the caller.

import { Minus, Plus } from "lucide-react";
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { useLocale } from "react-aria";

import { cx } from "./cx";
import { clamp, evaluateExpression, roundTo } from "./expression";
import styles from "./Field.module.css";

/** How long a run of key steps stays one edit (FR-18). */
export const STEP_BURST_MS = 500;

/** How far the pointer moves on a label before scrubbing starts (FR-19). */
export const SCRUB_THRESHOLD_PX = 3;

/** How long the invalid-input message stays (FR-21). */
export const INVALID_MESSAGE_MS = 5000;

export interface NumberFieldProps {
  /** The visible label; from the catalog. */
  label: string;
  /** The accessible name, which begins with the label; defaults to it. */
  accessibleName?: string;
  /** The value; `null` for none. Leave out for an uncontrolled field. */
  value?: number | null;
  /** The first value of an uncontrolled field. */
  defaultValue?: number;
  minValue?: number;
  maxValue?: number;
  /** One step of the arrow keys and of one pixel of scrubbing. */
  step?: number;
  /** Decimals shown and kept. */
  precision?: number;
  /** Shown after the value and accepted after typed text: `°`, `%`. */
  unit?: string;
  isDisabled?: boolean;
  /** Marks the field invalid from outside, with `errorMessage`. */
  isInvalid?: boolean;
  errorMessage?: string;
  /** The values differ (FR-22): the field is empty and shows `mixedLabel`. */
  isMixed?: boolean;
  mixedLabel?: string;
  /** Shown under the field when typed text is not accepted (FR-21). */
  invalidMessage?: string;
  /** Called when typed text is not accepted, to announce it. */
  onInvalid?: () => void;
  /** Called with a typed value, and with each step when there are no edit callbacks. */
  onChange?: (value: number) => void;
  /** Whether dragging on the label scrubs the value (FR-19). */
  scrub?: boolean;
  /** A continuous edit (a run of steps, a scrub) starts. */
  onEditStart?: () => void;
  /** Its value changes. */
  onEditChange?: (value: number) => void;
  /** It ends: committed, or cancelled by Escape or a cancelled pointer. */
  onEditEnd?: (cancelled: boolean) => void;
  /** Names of the stepper buttons; the buttons are shown when both are given. */
  incrementLabel?: string;
  decrementLabel?: string;
  /** The ID of an element that describes the field, such as "Changed from default". */
  describedBy?: string;
}

interface Scrub {
  pointerId: number;
  x: number;
  start: number;
  started: boolean;
  pending: number | null;
  frame: number;
}

export function NumberField({
  label,
  accessibleName,
  value: controlled,
  defaultValue,
  minValue = -Infinity,
  maxValue = Infinity,
  step = 1,
  precision = 3,
  unit = "",
  isDisabled = false,
  isInvalid = false,
  errorMessage,
  isMixed = false,
  mixedLabel,
  invalidMessage,
  onInvalid,
  onChange,
  scrub = false,
  onEditStart,
  onEditChange,
  onEditEnd,
  incrementLabel,
  decrementLabel,
  describedBy,
}: NumberFieldProps) {
  const { locale, direction } = useLocale();
  const id = useId();
  const messageId = `${id}-message`;
  const inputRef = useRef<HTMLInputElement>(null);
  const [internal, setInternal] = useState<number | null>(defaultValue ?? null);
  const current = controlled === undefined ? internal : controlled;
  const [draft, setDraft] = useState<string | null>(null);
  const [live, setLive] = useState<number | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const liveRef = useRef<number | null>(null);
  const burst = useRef<ReturnType<typeof setTimeout> | null>(null);
  const messageTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const scrubRef = useRef<Scrub | null>(null);
  // Enter keeps focus in the field with its text selected (FR-17): selected again when the
  // committed text renders and when the engine's value arrives, until the user types or leaves.
  const selectAfterRender = useRef(false);
  const [selectTick, setSelectTick] = useState(0);
  const continuous = onEditStart !== undefined;
  const callbacks = useRef({ onEditEnd });
  useEffect(() => {
    callbacks.current = { onEditEnd };
  });

  const format = (number: number) =>
    new Intl.NumberFormat(locale, {
      maximumFractionDigits: precision,
      useGrouping: false,
    }).format(number) + unit;
  const normalize = (number: number) => roundTo(clamp(number, minValue, maxValue), precision);

  const setLiveValue = (next: number | null) => {
    liveRef.current = next;
    setLive(next);
  };

  const clearBurst = () => {
    if (burst.current !== null) {
      clearTimeout(burst.current);
      burst.current = null;
    }
  };

  const endEdit = (cancelled: boolean) => {
    clearBurst();
    if (liveRef.current === null) {
      return;
    }
    setLiveValue(null);
    onEditEnd?.(cancelled);
  };

  // An edit still open when the field goes away ends committed.
  useEffect(
    () => () => {
      if (burst.current !== null) {
        clearTimeout(burst.current);
      }
      if (messageTimer.current !== null) {
        clearTimeout(messageTimer.current);
      }
      if (liveRef.current !== null) {
        callbacks.current.onEditEnd?.(false);
      }
    },
    [],
  );

  const showInvalid = () => {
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
  };

  const clearMessage = () => {
    if (messageTimer.current !== null) {
      clearTimeout(messageTimer.current);
      messageTimer.current = null;
    }
    setMessage(null);
  };

  const commit = (next: number) => {
    if (controlled === undefined) {
      setInternal(next);
    }
    onChange?.(next);
  };

  /** Commits typed text (FR-17); returns the committed value, if any. */
  const commitDraft = (): number | null => {
    if (draft === null) {
      return null;
    }
    setDraft(null);
    const empty = draft.trim() === "";
    if (empty && (isMixed || current === null)) {
      return null;
    }
    const evaluated = evaluateExpression(draft, locale, unit);
    if (evaluated === null) {
      showInvalid();
      return null;
    }
    const next = normalize(evaluated);
    if (!isMixed && current !== null && next === roundTo(current, precision)) {
      return null;
    }
    commit(next);
    return next;
  };

  /** One step from the keyboard or a stepper button (FR-18). */
  const stepBy = (steps: number) => {
    const committed = commitDraft();
    const base = liveRef.current ?? committed ?? (isMixed ? null : current);
    if (base === null || isDisabled) {
      return;
    }
    const next = normalize(base + steps * step);
    if (!continuous) {
      commit(next);
      return;
    }
    if (liveRef.current === null) {
      onEditStart();
    }
    setLiveValue(next);
    onEditChange?.(next);
    clearBurst();
    burst.current = setTimeout(() => {
      endEdit(false);
    }, STEP_BURST_MS);
  };

  const fraction = Math.max(0.1, 10 ** -precision / step);

  const onKeyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    const multiplier = event.shiftKey ? 10 : event.altKey ? fraction : 1;
    switch (event.key) {
      case "ArrowUp":
        event.preventDefault();
        stepBy(multiplier);
        break;
      case "ArrowDown":
        event.preventDefault();
        stepBy(-multiplier);
        break;
      case "PageUp":
        event.preventDefault();
        stepBy(10);
        break;
      case "PageDown":
        event.preventDefault();
        stepBy(-10);
        break;
      case "Enter":
        event.preventDefault();
        if (liveRef.current !== null) {
          endEdit(false);
        } else {
          commitDraft();
        }
        selectAfterRender.current = true;
        setSelectTick((tick) => tick + 1);
        break;
      case "Escape":
        if (draft !== null) {
          event.preventDefault();
          setDraft(null);
        }
        break;
      default:
    }
  };

  const onBlur = () => {
    selectAfterRender.current = false;
    commitDraft();
    endEdit(false);
  };

  // Scrubbing on the label (FR-19).
  const scrubbable = scrub && continuous && !isDisabled && !isMixed && current !== null;

  const finishScrub = (cancelled: boolean) => {
    const state = scrubRef.current;
    scrubRef.current = null;
    if (state === null) {
      return;
    }
    cancelAnimationFrame(state.frame);
    if (!state.started) {
      return;
    }
    if (!cancelled && state.pending !== null && state.pending !== liveRef.current) {
      setLiveValue(state.pending);
      onEditChange?.(state.pending);
    }
    endEdit(cancelled);
  };

  useEffect(() => {
    const onWindowKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && scrubRef.current?.started === true) {
        event.preventDefault();
        event.stopPropagation();
        finishScrub(true);
      }
    };
    window.addEventListener("keydown", onWindowKey, true);
    return () => {
      window.removeEventListener("keydown", onWindowKey, true);
    };
  });

  const onPointerDown = (event: React.PointerEvent<HTMLLabelElement>) => {
    if (!scrubbable || event.button !== 0) {
      return;
    }
    event.preventDefault();
    const committed = commitDraft();
    try {
      event.currentTarget.setPointerCapture(event.pointerId);
    } catch {
      // A pointer the browser no longer tracks; the drag still works while over the label.
    }
    scrubRef.current = {
      pointerId: event.pointerId,
      x: event.clientX,
      start: committed ?? current,
      started: false,
      pending: null,
      frame: 0,
    };
  };

  const onPointerMove = (event: React.PointerEvent<HTMLLabelElement>) => {
    const state = scrubRef.current;
    if (state?.pointerId !== event.pointerId) {
      return;
    }
    const dx = (event.clientX - state.x) * (direction === "rtl" ? -1 : 1);
    if (!state.started) {
      if (Math.abs(dx) < SCRUB_THRESHOLD_PX) {
        return;
      }
      state.started = true;
      onEditStart?.();
      setLiveValue(state.start);
    }
    const multiplier = event.shiftKey ? 10 : event.altKey ? fraction : 1;
    state.pending = normalize(state.start + dx * step * multiplier);
    if (state.frame === 0) {
      state.frame = requestAnimationFrame(() => {
        state.frame = 0;
        if (scrubRef.current === state && state.pending !== null) {
          setLiveValue(state.pending);
          onEditChange?.(state.pending);
        }
      });
    }
  };

  const shown =
    draft ?? (live !== null ? format(live) : current === null || isMixed ? "" : format(current));
  useLayoutEffect(() => {
    const input = inputRef.current;
    if (selectAfterRender.current && input !== null && document.activeElement === input) {
      input.select();
    }
  }, [selectTick, shown]);
  const numeric = live ?? (isMixed ? null : current);
  const error = message ?? (isInvalid ? errorMessage : undefined);
  const steppers = incrementLabel !== undefined && decrementLabel !== undefined;

  return (
    <div
      className={cx(styles.field)}
      data-disabled={isDisabled || undefined}
      data-mixed={(isMixed && live === null) || undefined}
    >
      <label
        htmlFor={id}
        className={cx(styles.label, scrubbable && styles.scrub)}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={() => {
          finishScrub(false);
        }}
        onPointerCancel={() => {
          finishScrub(true);
        }}
        onLostPointerCapture={() => {
          finishScrub(false);
        }}
      >
        {label}
      </label>
      <div
        className={cx(styles.control)}
        data-invalid={error !== undefined || undefined}
        data-disabled={isDisabled || undefined}
      >
        <input
          ref={inputRef}
          id={id}
          className={cx(styles.input)}
          type="text"
          inputMode="decimal"
          role="spinbutton"
          autoComplete="off"
          spellCheck={false}
          aria-label={accessibleName}
          aria-valuenow={numeric ?? undefined}
          aria-valuemin={Number.isFinite(minValue) ? minValue : undefined}
          aria-valuemax={Number.isFinite(maxValue) ? maxValue : undefined}
          aria-valuetext={numeric !== null ? format(numeric) : isMixed ? mixedLabel : undefined}
          aria-invalid={error !== undefined || undefined}
          aria-describedby={
            [error !== undefined ? messageId : undefined, describedBy]
              .filter((part) => part !== undefined)
              .join(" ") || undefined
          }
          disabled={isDisabled}
          placeholder={isMixed && live === null ? mixedLabel : undefined}
          value={shown}
          onChange={(event) => {
            selectAfterRender.current = false;
            clearMessage();
            if (liveRef.current !== null) {
              endEdit(false);
            }
            setDraft(event.target.value);
          }}
          onFocus={(event) => {
            event.currentTarget.select();
          }}
          onKeyDown={onKeyDown}
          onBlur={onBlur}
        />
        {steppers && (
          <>
            <button
              type="button"
              tabIndex={-1}
              className={cx(styles.stepper)}
              aria-label={decrementLabel}
              aria-controls={id}
              disabled={isDisabled}
              onClick={() => {
                stepBy(-1);
              }}
            >
              <Minus aria-hidden size="1em" />
            </button>
            <button
              type="button"
              tabIndex={-1}
              className={cx(styles.stepper)}
              aria-label={incrementLabel}
              aria-controls={id}
              disabled={isDisabled}
              onClick={() => {
                stepBy(1);
              }}
            >
              <Plus aria-hidden size="1em" />
            </button>
          </>
        )}
      </div>
      {error !== undefined && (
        <div id={messageId} className={cx(styles.error)}>
          {error}
        </div>
      )}
    </div>
  );
}
