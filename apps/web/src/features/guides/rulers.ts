// The rulers (SPEC-EDT-011 FR-4 – FR-10, section 8): tick marks from the engine's `Rulers`
// view model, which computes the scale (FR-8), drawn on a 2D canvas per ruler; and presses
// on a ruler forwarded to the engine as `PointerDown` with `ruler`, so that the session
// drags a guide whatever the tool (FR-26, SPEC-EDT-003 FR-1).

import type {
  EngineClient,
  GuideAxis,
  Modifiers,
  PointerButton,
  RulerScale,
} from "@chromavel/engine-client";

import { activeLocale } from "../../i18n/catalog";

/** A ruler's thickness, CSS px (FR-4). */
export const RULER_SIZE = 24;

export interface RulerMarks {
  /** Major ticks: position along the ruler, CSS px, and label. */
  majors: { at: number; label: string }[];
  /** Minor ticks, CSS px along the ruler. */
  minors: number[];
}

/** A number formatter for labels with `decimals` decimals in the interface's locale (FR-10). */
export function labelFormat(decimals: number): Intl.NumberFormat {
  const options = { minimumFractionDigits: decimals, maximumFractionDigits: decimals };
  try {
    return new Intl.NumberFormat(activeLocale(), options);
  } catch {
    return new Intl.NumberFormat("en", options);
  }
}

/** The ticks of `scale` over a ruler `length` CSS px long; nothing is computed here that
 * the scale does not say (FR-8). */
export function rulerMarks(
  scale: RulerScale,
  length: number,
  format: Intl.NumberFormat,
): RulerMarks {
  const majors: RulerMarks["majors"] = [];
  const minors: number[] = [];
  if (!(scale.spacing > 0) || !Number.isFinite(scale.first) || !(length > 0)) {
    return { majors, minors };
  }
  const divisions = Math.max(1, scale.divisions);
  const minor = scale.spacing / divisions;
  for (let k = 0; ; k += 1) {
    const at = scale.first + k * scale.spacing;
    if (at > length) break;
    if (at >= 0) {
      // −0 reads as 0.
      const value = scale.firstValue + k * scale.step;
      majors.push({ at, label: format.format(value === 0 ? 0 : value) });
    }
    for (let m = 1; m < divisions; m += 1) {
      const tick = at + m * minor;
      if (tick >= 0 && tick <= length) minors.push(tick);
    }
  }
  return { majors, minors };
}

/** The colors of a ruler, from the design tokens of the element's theme. */
function colors(element: Element) {
  const style = getComputedStyle(element);
  const token = (name: string, fallback: string) => style.getPropertyValue(name).trim() || fallback;
  return {
    surface: token("--color-surface", "#fff"),
    border: token("--color-border", "#ccc"),
    text: token("--color-text-muted", "#666"),
    selected: token("--color-selected", "rgba(0,0,0,0.1)"),
    font: `${token("--font-size-xs", "10px")} ${style.fontFamily || "sans-serif"}`,
  };
}

/**
 * Draws `scale` on `canvas`, the ruler along `axis`: `horizontal` is the top ruler (along
 * x), `vertical` the left one, whose labels read upward. `null` draws an empty ruler.
 */
export function drawRuler(
  canvas: HTMLCanvasElement,
  orientation: "horizontal" | "vertical",
  scale: RulerScale | null,
  decimals: number,
): void {
  const ratio = window.devicePixelRatio || 1;
  const width = canvas.clientWidth;
  const height = canvas.clientHeight;
  const pixelWidth = Math.round(width * ratio);
  const pixelHeight = Math.round(height * ratio);
  if (canvas.width !== pixelWidth) canvas.width = pixelWidth;
  if (canvas.height !== pixelHeight) canvas.height = pixelHeight;
  const context = canvas.getContext("2d");
  if (context === null) return;
  const palette = colors(canvas);
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  context.fillStyle = palette.surface;
  context.fillRect(0, 0, width, height);
  const along = orientation === "horizontal" ? width : height;
  const across = orientation === "horizontal" ? height : width;
  // Draws in the ruler's own frame: x along it, y across it from the outer edge.
  if (orientation === "vertical") {
    context.transform(0, 1, 1, 0, 0, 0);
  }
  if (scale?.selection !== undefined) {
    const [start, end] = scale.selection;
    context.fillStyle = palette.selected;
    context.fillRect(start, 0, end - start, across);
  }
  // The hairline toward the canvas.
  context.fillStyle = palette.border;
  context.fillRect(0, across - 1, along, 1);
  if (scale === null) return;
  const marks = rulerMarks(scale, along, labelFormat(decimals));
  const pixel = 1 / ratio;
  context.fillStyle = palette.text;
  for (const at of marks.minors) {
    context.fillRect(Math.round(at * ratio) / ratio, across - 5, pixel, 5);
  }
  context.font = palette.font;
  context.textBaseline = "top";
  for (const { at, label } of marks.majors) {
    const x = Math.round(at * ratio) / ratio;
    context.fillRect(x, 0, pixel, across);
    if (orientation === "horizontal") {
      context.fillText(label, x + 3, 2);
    } else {
      // Upward along the left ruler: rotated a quarter turn back.
      context.save();
      context.setTransform(ratio, 0, 0, ratio, 0, 0);
      context.translate(2, x - 3);
      context.rotate(-Math.PI / 2);
      context.fillText(label, 0, 0);
      context.restore();
    }
  }
}

/** The event's time on the engine's clock, as the canvas's input sends it. */
function at(event: Event): number {
  return performance.timeOrigin + event.timeStamp;
}

const BUTTONS: PointerButton[] = ["Primary", "Middle", "Secondary"];

/**
 * Forwards a primary press on `ruler`, and the rest of that pointer's gesture, to the
 * engine with positions relative to `layer`, the canvas; the press carries `axis`, the
 * guides that ruler creates. The canvas takes focus, so that Escape cancels the drag.
 * Returns a function that removes the listeners.
 */
export function connectRulerInput(
  ruler: HTMLElement,
  layer: HTMLElement,
  axis: GuideAxis,
  client: Pick<EngineClient, "sendInput">,
  applePlatform: boolean,
): () => void {
  let pointer: number | null = null;
  const position = (event: PointerEvent): [number, number] => {
    const rect = layer.getBoundingClientRect();
    return [event.clientX - rect.left, event.clientY - rect.top];
  };
  const modifiers = (event: PointerEvent): Modifiers => ({
    shift: event.shiftKey,
    alt: event.altKey,
    mod: event.ctrlKey || (applePlatform && event.metaKey),
  });
  const kind = (event: PointerEvent) =>
    event.pointerType === "touch" ? "Touch" : event.pointerType === "pen" ? "Pen" : "Mouse";
  const fields = (event: PointerEvent) =>
    ({
      pointerId: event.pointerId,
      position: position(event),
      buttons: event.buttons,
      modifiers: modifiers(event),
      pointerType: kind(event),
    }) as const;
  const down = (event: PointerEvent) => {
    if (event.button !== 0 || pointer !== null) return;
    event.preventDefault();
    pointer = event.pointerId;
    try {
      ruler.setPointerCapture(event.pointerId);
    } catch {
      // Already gone: its `pointerup` ends the drag.
    }
    layer.focus({ preventScroll: true });
    client.sendInput(
      {
        type: "PointerDown",
        ...fields(event),
        button: BUTTONS[event.button] ?? "Other",
        pressure: event.pressure,
        ruler: axis,
      },
      at(event),
    );
  };
  const move = (event: PointerEvent) => {
    if (event.pointerId !== pointer) return;
    client.sendInput(
      { type: "PointerMove", ...fields(event), pressure: event.pressure },
      at(event),
    );
  };
  const up = (event: PointerEvent) => {
    if (event.pointerId !== pointer) return;
    pointer = null;
    client.sendInput({ type: "PointerUp", ...fields(event), button: "Primary" }, at(event));
  };
  const cancel = (event: PointerEvent) => {
    if (event.pointerId !== pointer) return;
    pointer = null;
    client.sendInput({ type: "PointerCancel", pointerId: event.pointerId }, at(event));
  };
  const menu = (event: Event) => {
    event.preventDefault();
  };
  ruler.addEventListener("pointerdown", down);
  ruler.addEventListener("pointermove", move);
  ruler.addEventListener("pointerup", up);
  ruler.addEventListener("pointercancel", cancel);
  ruler.addEventListener("lostpointercapture", cancel);
  ruler.addEventListener("contextmenu", menu);
  return () => {
    ruler.removeEventListener("pointerdown", down);
    ruler.removeEventListener("pointermove", move);
    ruler.removeEventListener("pointerup", up);
    ruler.removeEventListener("pointercancel", cancel);
    ruler.removeEventListener("lostpointercapture", cancel);
    ruler.removeEventListener("contextmenu", menu);
  };
}
