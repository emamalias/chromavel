// The canvas host's link to the engine (SPEC-EDT-001 section 5, FR-9, FR-10, TR-4): the
// editor's canvas moves to the engine's worker, which draws on it; its size, pixel ratio
// and the theme's pasteboard color follow as commands. Until stored projects arrive
// (M3.11) the editor opens a new design.

import type { Color, Command, EngineClient } from "@chromavel/engine-client";

/** A canvas size as `SetCanvasSize` takes it. */
export interface CanvasMeasure {
  /** CSS pixels. */
  size: [number, number];
  devicePixelRatio: number;
  /** The backing size in device pixels (TR-4). */
  pixelSize: [number, number];
}

/** How far pixel snapping can move a device-pixel edge from CSS size × ratio. */
const SNAPPING_TOLERANCE_PX = 2;

/**
 * The size of a canvas `rect` CSS pixels large at `devicePixelRatio`. The device-pixel
 * content box of its resize entry (`box`) is exact, since it accounts for pixel snapping,
 * but Safari and Firefox lack it, and Playwright's device-scale emulation reports it in
 * CSS pixels; when it disagrees with the CSS size times the ratio by more than snapping
 * can explain, the product is used instead.
 */
export function measureCanvas(
  rect: { width: number; height: number },
  devicePixelRatio: number,
  box?: { inlineSize: number; blockSize: number },
): CanvasMeasure {
  const width = Math.round(rect.width * devicePixelRatio);
  const height = Math.round(rect.height * devicePixelRatio);
  const exact =
    box !== undefined &&
    Math.abs(box.inlineSize - width) <= SNAPPING_TOLERANCE_PX &&
    Math.abs(box.blockSize - height) <= SNAPPING_TOLERANCE_PX;
  return {
    size: [rect.width, rect.height],
    devicePixelRatio,
    pixelSize: exact ? [box.inlineSize, box.blockSize] : [width, height],
  };
}

/**
 * A computed CSS color (`rgb()`, `rgba()` or `color(srgb …)`, as browsers serialize
 * them) as a protocol color, sRGB with straight alpha in 0 – 1; `null` for other forms.
 */
export function parseCssColor(value: string): Color | null {
  const srgb = /^color\(srgb ([\d.e+-]+) ([\d.e+-]+) ([\d.e+-]+)(?: \/ ([\d.e+-]+))?\)$/.exec(
    value.trim(),
  );
  if (srgb !== null) {
    return checked([srgb[1], srgb[2], srgb[3], srgb[4] ?? "1"].map(Number), 1);
  }
  const rgb = /^rgba?\(\s*([\d.]+)[\s,]+([\d.]+)[\s,]+([\d.]+)(?:\s*[,/]\s*([\d.]+%?))?\s*\)$/.exec(
    value.trim(),
  );
  if (rgb === null) return null;
  const alpha = rgb[4] ?? "1";
  const a = alpha.endsWith("%") ? Number(alpha.slice(0, -1)) / 100 : Number(alpha);
  return checked([Number(rgb[1]), Number(rgb[2]), Number(rgb[3]), a * 255], 255);
}

/** `components` divided by `scale`, or `null` if one is out of range. */
function checked(components: number[], scale: number): Color | null {
  const color = components.map((component) => component / scale);
  if (color.length !== 4 || color.some((c) => !Number.isFinite(c) || c < 0 || c > 1)) return null;
  return [color[0] ?? 0, color[1] ?? 0, color[2] ?? 0, color[3] ?? 1];
}

/** What the canvas host needs from the engine client. */
export type CanvasClient = Pick<EngineClient, "attachCanvas" | "dispatch">;

/** The backing size last sent to the engine, for the end-to-end tests (T-8). */
let backingSize: [number, number] | null = null;

/** The device-pixel size of the canvas last sent with `SetCanvasSize`; `null` before. */
export function canvasBackingSize(): [number, number] | null {
  return backingSize;
}

/**
 * Creates a canvas in `host`, moves it to the engine and keeps its size, pixel ratio
 * and pasteboard color current; `onThemeChange` subscribes to theme changes. Returns a
 * function that stops and removes the canvas. Each call makes a new canvas, as one can
 * be transferred only once; the engine draws on the canvas attached last.
 */
export function connectCanvas(
  host: HTMLElement,
  client: CanvasClient,
  options: {
    className: string;
    onThemeChange: (listener: () => void) => () => void;
    window?: Window;
  },
): () => void {
  const view = options.window ?? window;
  const canvas = view.document.createElement("canvas");
  canvas.setAttribute("aria-hidden", "true");
  canvas.className = options.className;
  host.prepend(canvas);
  client.attachCanvas(canvas.transferControlToOffscreen());

  const send = (command: Command) => {
    // A rejection means the client failed or was disposed; its status reports that.
    client.dispatch(command).catch(() => undefined);
  };

  let last: CanvasMeasure | null = null;
  let entryBox: { inlineSize: number; blockSize: number } | undefined;
  const resize = () => {
    const rect = canvas.getBoundingClientRect();
    const next = measureCanvas(rect, view.devicePixelRatio, entryBox);
    if (last !== null && sameMeasure(last, next)) return;
    last = next;
    backingSize = next.pixelSize;
    send({ type: "SetCanvasSize", ...next });
  };
  const observer = new ResizeObserver(([entry]) => {
    entryBox =
      entry !== undefined && "devicePixelContentBoxSize" in entry
        ? entry.devicePixelContentBoxSize[0]
        : undefined;
    resize();
  });
  try {
    observer.observe(canvas, { box: "device-pixel-content-box" });
  } catch {
    observer.observe(canvas);
  }

  // A pixel-ratio change (another display, browser zoom) without a resize entry, where
  // the device-pixel content box is not observed.
  let ratioQuery: MediaQueryList | null = null;
  const watchRatio = () => {
    ratioQuery?.removeEventListener("change", onRatio);
    ratioQuery = view.matchMedia(`(resolution: ${String(view.devicePixelRatio)}dppx)`);
    ratioQuery.addEventListener("change", onRatio);
  };
  const onRatio = () => {
    entryBox = undefined;
    resize();
    watchRatio();
  };
  watchRatio();

  // The pasteboard is the host's background, which the theme sets.
  let pasteboard: string | null = null;
  let themeFrame = 0;
  const updatePasteboard = () => {
    const value = view.getComputedStyle(host).backgroundColor;
    const color = parseCssColor(value);
    if (color === null || value === pasteboard) return;
    pasteboard = value;
    send({ type: "SetPasteboard", color });
  };
  // The theme's attribute and the styles it selects apply after the change notification.
  const themeChanged = () => {
    view.cancelAnimationFrame(themeFrame);
    themeFrame = view.requestAnimationFrame(updatePasteboard);
  };
  const scheme = view.matchMedia("(prefers-color-scheme: dark)");
  scheme.addEventListener("change", themeChanged);
  const unsubscribeTheme = options.onThemeChange(themeChanged);
  updatePasteboard();

  return () => {
    observer.disconnect();
    ratioQuery?.removeEventListener("change", onRatio);
    scheme.removeEventListener("change", themeChanged);
    unsubscribeTheme();
    view.cancelAnimationFrame(themeFrame);
    canvas.remove();
  };
}

function sameMeasure(a: CanvasMeasure, b: CanvasMeasure): boolean {
  return (
    a.size[0] === b.size[0] &&
    a.size[1] === b.size[1] &&
    a.devicePixelRatio === b.devicePixelRatio &&
    a.pixelSize[0] === b.pixelSize[0] &&
    a.pixelSize[1] === b.pixelSize[1]
  );
}

/** The size of the design the editor opens (SPEC-EDT-001 step 8): Full HD. */
export const NEW_DESIGN_SIZE: [number, number] = [1920, 1080];

/** Clients that were asked to open the new design, so a remounted editor keeps it. */
const opened = new WeakSet<object>();

/**
 * Opens a new white design of `NEW_DESIGN_SIZE` in `client`'s engine, once per client:
 * the editor's document until stored projects arrive (M3.11). The viewport then fits
 * its artboard (FR-9).
 */
export function openNewDesign(
  client: Pick<EngineClient, "dispatch">,
  names: { name: string; pageName: string; artboardName: string },
): void {
  if (opened.has(client)) return;
  opened.add(client);
  client
    .dispatch({ type: "NewDocument", ...names, artboardSize: NEW_DESIGN_SIZE })
    .catch(() => undefined);
}
