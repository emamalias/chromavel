// @vitest-environment jsdom
// The canvas host's input (SPEC-EDT-001 section 5, FR-4, FR-5, TR-2): wheel normalization,
// Safari's gesture events, Space-drag, middle-button and two-finger touch pans, the hand
// cursors, and the suppressed browser defaults. The real browsers are exercised by T-12.
import type { Command, CommandOutcome, InputEvent } from "@chromavel/engine-client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { connectInput, normalizeWheel, type WheelLike } from "./canvas-input";

function wheel(fields: Partial<WheelLike>): WheelLike {
  return {
    deltaX: 0,
    deltaY: 0,
    deltaMode: 0,
    clientX: 110,
    clientY: 70,
    ctrlKey: false,
    metaKey: false,
    shiftKey: false,
    ...fields,
  };
}

const origin = { left: 10, top: 20 };

test("wheel deltas are normalized to lines or pixels", () => {
  // A mouse-wheel notch as Chromium reports it: 3 lines per 100 px.
  expect(normalizeWheel(wheel({ deltaY: 100 }), origin, false)).toEqual({
    type: "Wheel",
    delta: [0, 3],
    unit: "Lines",
    position: [100, 50],
    zoomModifier: false,
    shift: false,
  });
  expect(normalizeWheel(wheel({ deltaY: -150 }), origin, false).delta).toEqual([0, -4.5]);
  // Trackpad scrolling: pixels on both axes.
  expect(normalizeWheel(wheel({ deltaX: 4, deltaY: 50 }), origin, false)).toMatchObject({
    delta: [4, 50],
    unit: "Pixels",
  });
  expect(normalizeWheel(wheel({ deltaY: 7.5 }), origin, false).unit).toBe("Pixels");
  // Line and page modes.
  expect(normalizeWheel(wheel({ deltaY: 3, deltaMode: 1 }), origin, false)).toMatchObject({
    delta: [0, 3],
    unit: "Lines",
  });
  expect(normalizeWheel(wheel({ deltaY: 1, deltaMode: 2 }), origin, false)).toMatchObject({
    delta: [0, 20],
    unit: "Lines",
  });
});

test("the zoom modifier is Ctrl, and Cmd on Apple platforms", () => {
  expect(normalizeWheel(wheel({ ctrlKey: true }), origin, false).zoomModifier).toBe(true);
  expect(normalizeWheel(wheel({ metaKey: true }), origin, false).zoomModifier).toBe(false);
  expect(normalizeWheel(wheel({ metaKey: true }), origin, true).zoomModifier).toBe(true);
  expect(normalizeWheel(wheel({ shiftKey: true }), origin, false).shift).toBe(true);
});

let layer: HTMLElement;
let sent: InputEvent[];
let dispatched: Command[];
let selectionEmpty: boolean;
let stop: () => void;
let capture: ReturnType<typeof vi.fn<(pointerId: number) => void>>;

beforeEach(() => {
  layer = document.createElement("div");
  document.body.append(layer);
  vi.spyOn(layer, "getBoundingClientRect").mockReturnValue({
    left: 10,
    top: 20,
    width: 500,
    height: 300,
  } as DOMRect);
  capture = vi.fn<(pointerId: number) => void>();
  layer.setPointerCapture = capture;
  sent = [];
  dispatched = [];
  selectionEmpty = true;
  stop = connectInput(
    layer,
    {
      sendInput: (event) => {
        sent.push(event);
      },
      dispatch: (command) => {
        dispatched.push(command);
        return Promise.resolve({ type: "CommandOutcome", created: [] } as CommandOutcome);
      },
    },
    { applePlatform: false, selectionEmpty: () => selectionEmpty },
  );
});

afterEach(() => {
  stop();
  layer.remove();
  vi.restoreAllMocks();
});

/** A pointer event; jsdom has no `PointerEvent`, so a mouse event with its fields. */
function pointer(
  type: string,
  fields: { pointerId?: number; pointerType?: string; button?: number; x: number; y: number },
): Event {
  const event = new MouseEvent(type, {
    bubbles: true,
    cancelable: true,
    button: fields.button ?? 0,
    clientX: fields.x,
    clientY: fields.y,
  });
  Object.defineProperties(event, {
    pointerId: { value: fields.pointerId ?? 1 },
    pointerType: { value: fields.pointerType ?? "mouse" },
  });
  layer.dispatchEvent(event);
  return event;
}

function key(type: "keydown" | "keyup", target: EventTarget = document.body): Event {
  const event = new KeyboardEvent(type, {
    code: "Space",
    key: " ",
    bubbles: true,
    cancelable: true,
  });
  target.dispatchEvent(event);
  return event;
}

test("a wheel over the canvas is sent and never scrolls or zooms the page", () => {
  const event = new WheelEvent("wheel", {
    deltaY: 100,
    clientX: 60,
    clientY: 40,
    ctrlKey: true,
    cancelable: true,
  });
  layer.dispatchEvent(event);
  expect(event.defaultPrevented).toBe(true);
  expect(sent).toEqual([
    {
      type: "Wheel",
      delta: [0, 3],
      unit: "Lines",
      position: [50, 20],
      zoomModifier: true,
      shift: false,
    },
  ]);
});

test("Safari's pinch gesture is sent as relative scales", () => {
  const gesture = (type: string, scale: number) => {
    const event = new UIEvent(type, { cancelable: true });
    Object.defineProperties(event, {
      scale: { value: scale },
      clientX: { value: 110 },
      clientY: { value: 70 },
    });
    layer.dispatchEvent(event);
    return event;
  };
  expect(gesture("gesturestart", 1).defaultPrevented).toBe(true);
  gesture("gesturechange", 1.5);
  gesture("gesturechange", 3);
  expect(gesture("gestureend", 3).defaultPrevented).toBe(true);
  expect(sent).toEqual([
    { type: "Pinch", scale: 1.5, center: [100, 50] },
    { type: "Pinch", scale: 2, center: [100, 50] },
  ]);
});

test("Space-drag pans with the hand cursors; Space in a text field types", () => {
  const field = document.createElement("input");
  document.body.append(field);
  expect(key("keydown", field).defaultPrevented).toBe(false);
  expect(layer.dataset.pan).toBeUndefined();
  field.remove();

  // A plain drag does not pan.
  pointer("pointerdown", { x: 0, y: 0 });
  pointer("pointermove", { x: 5, y: 5 });
  pointer("pointerup", { x: 5, y: 5 });
  expect(sent).toEqual([]);

  expect(key("keydown").defaultPrevented).toBe(true);
  expect(layer.dataset.pan).toBe("ready");
  pointer("pointerdown", { x: 10, y: 10 });
  expect(capture).toHaveBeenCalledWith(1);
  expect(layer.dataset.pan).toBe("active");
  pointer("pointermove", { x: 15, y: 13 });
  // Releasing Space mid-drag keeps panning until the pointer is released.
  key("keyup");
  pointer("pointermove", { x: 20, y: 13 });
  expect(layer.dataset.pan).toBe("active");
  pointer("pointerup", { x: 20, y: 13 });
  expect(layer.dataset.pan).toBeUndefined();
  expect(sent).toEqual([
    { type: "Pan", delta: [5, 3] },
    { type: "Pan", delta: [5, 0] },
  ]);
});

test("Space on a button activates it rather than starting a pan", () => {
  const button = document.createElement("button");
  document.body.append(button);
  expect(key("keydown", button).defaultPrevented).toBe(false);
  expect(layer.dataset.pan).toBeUndefined();
  button.remove();
});

test("the middle button pans without autoscroll", () => {
  const down = pointer("pointerdown", { button: 1, x: 0, y: 0 });
  expect(down.defaultPrevented).toBe(true);
  const mouse = new MouseEvent("mousedown", { button: 1, cancelable: true });
  layer.dispatchEvent(mouse);
  expect(mouse.defaultPrevented).toBe(true);
  pointer("pointermove", { x: -4, y: 6 });
  pointer("pointercancel", { x: -4, y: 6 });
  pointer("pointermove", { x: 0, y: 0 });
  expect(sent).toEqual([{ type: "Pan", delta: [-4, 6] }]);
});

test("two touch points pan by their center and pinch by their distance", () => {
  pointer("pointerdown", { pointerId: 1, pointerType: "touch", x: 10, y: 20 });
  // One finger belongs to the active tool (M3.2).
  pointer("pointermove", { pointerId: 1, pointerType: "touch", x: 12, y: 20 });
  expect(sent).toEqual([]);
  pointer("pointerdown", { pointerId: 2, pointerType: "touch", x: 112, y: 20 });
  pointer("pointermove", { pointerId: 2, pointerType: "touch", x: 212, y: 20 });
  expect(sent).toEqual([
    { type: "Pan", delta: [50, 0] },
    { type: "Pinch", scale: 2, center: [102, 0] },
  ]);
  pointer("pointerup", { pointerId: 2, pointerType: "touch", x: 212, y: 20 });
  pointer("pointermove", { pointerId: 1, pointerType: "touch", x: 0, y: 0 });
  expect(sent).toHaveLength(2);
});

test("disconnecting removes the listeners", () => {
  stop();
  layer.dispatchEvent(new WheelEvent("wheel", { deltaY: 100, cancelable: true }));
  key("keydown");
  expect(sent).toEqual([]);
  expect(layer.dataset.pan).toBeUndefined();
  stop = () => undefined;
});

/** A key pressed on the canvas; returns whether the browser's default action was kept. */
function press(key: string, modifiers: KeyboardEventInit = {}, target: Element = layer): boolean {
  return target.dispatchEvent(
    new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...modifiers }),
  );
}

test("t7 arrows and Page Up and Down on the focused canvas pan it", () => {
  expect(press("ArrowRight")).toBe(false);
  press("ArrowLeft", { shiftKey: true });
  press("ArrowDown");
  press("ArrowUp", { shiftKey: true });
  press("PageDown");
  press("PageUp", { shiftKey: true });
  const deltas = dispatched.map((command) => (command.type === "PanBy" ? command.delta : null));
  expect(deltas).toEqual([
    [-40, 0],
    [400, 0],
    [0, -40],
    [0, 400],
    [0, -240],
    [400, 0],
  ]);
});

test("arrows do not pan with a selection, with modifiers, or outside the canvas", () => {
  selectionEmpty = false;
  expect(press("ArrowRight")).toBe(true);
  // Page keys pan whatever is selected.
  press("PageDown");
  selectionEmpty = true;
  press("ArrowRight", { ctrlKey: true });
  press("ArrowRight", { altKey: true });
  press("a");
  const child = document.createElement("button");
  layer.append(child);
  press("ArrowRight", {}, child);
  expect(dispatched).toEqual([{ type: "PanBy", delta: [0, -240] }]);
});
