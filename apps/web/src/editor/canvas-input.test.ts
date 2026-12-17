// @vitest-environment jsdom
// The canvas host's input (SPEC-EDT-001 section 5, FR-4, FR-5, TR-2; SPEC-EDT-003 T-11):
// wheel normalization, Safari's gesture events, pointer forwarding with capture, coalesced
// events, cancels and the second touch, two-finger pans, the key routing, `Blur`, the
// engine's cursor, and the suppressed browser defaults. The real browsers are exercised by
// SPEC-EDT-001 T-12 and SPEC-EDT-003 T-12.
import type { Command, CommandOutcome, InputEvent, ToolState } from "@chromavel/engine-client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createStore } from "zustand/vanilla";

import { connectCursor, connectInput, normalizeWheel, type WheelLike } from "./canvas-input";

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
let times: number[];
let dispatched: Command[];
let selectionEmpty: boolean;
let nudges: number;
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
  layer.tabIndex = 0;
  sent = [];
  times = [];
  dispatched = [];
  selectionEmpty = true;
  nudges = 0;
  stop = connectInput(
    layer,
    {
      sendInput: (event, time) => {
        sent.push(event);
        if (time !== undefined) times.push(time);
      },
      dispatch: (command) => {
        dispatched.push(command);
        return Promise.resolve({ type: "CommandOutcome", created: [] } as CommandOutcome);
      },
    },
    {
      applePlatform: false,
      selectionEmpty: () => selectionEmpty,
      onNudge: () => {
        nudges += 1;
      },
    },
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
  fields: {
    pointerId?: number;
    pointerType?: string;
    button?: number;
    buttons?: number;
    shiftKey?: boolean;
    coalesced?: [number, number][];
    x: number;
    y: number;
  },
): Event {
  const event = new MouseEvent(type, {
    bubbles: true,
    cancelable: true,
    button: fields.button ?? 0,
    buttons: fields.buttons ?? 0,
    shiftKey: fields.shiftKey ?? false,
    clientX: fields.x,
    clientY: fields.y,
  });
  Object.defineProperties(event, {
    pointerId: { value: fields.pointerId ?? 1 },
    pointerType: { value: fields.pointerType ?? "mouse" },
    pressure: { value: 0.5 },
  });
  const coalesced = fields.coalesced;
  if (coalesced !== undefined) {
    Object.defineProperty(event, "getCoalescedEvents", {
      value: () => coalesced.map(([clientX, clientY]) => ({ clientX, clientY })),
    });
  }
  layer.dispatchEvent(event);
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

test("t11 pointer events are forwarded with capture, focus and their fields", () => {
  // SPEC-EDT-003 FR-1, FR-2, TR-2.
  const down = pointer("pointerdown", { x: 30, y: 40, buttons: 1, shiftKey: true });
  expect(down.defaultPrevented).toBe(false);
  expect(capture).toHaveBeenCalledWith(1);
  expect(document.activeElement).toBe(layer);
  pointer("pointermove", {
    x: 35,
    y: 44,
    buttons: 1,
    coalesced: [
      [32, 41],
      [34, 43],
      [35, 44],
    ],
  });
  pointer("pointerup", { x: 35, y: 44 });
  // Hover with no button, and leaving the canvas.
  pointer("pointermove", { x: 50, y: 50 });
  pointer("pointerleave", { x: 600, y: 50 });
  const modifiers = { shift: false, alt: false, mod: false };
  expect(sent).toEqual([
    {
      type: "PointerDown",
      pointerId: 1,
      position: [20, 20],
      button: "Primary",
      buttons: 1,
      modifiers: { ...modifiers, shift: true },
      pointerType: "Mouse",
      pressure: 0.5,
    },
    {
      type: "PointerMove",
      pointerId: 1,
      position: [25, 24],
      buttons: 1,
      modifiers,
      pointerType: "Mouse",
      pressure: 0.5,
      coalesced: [
        [22, 21],
        [24, 23],
      ],
    },
    {
      type: "PointerUp",
      pointerId: 1,
      position: [25, 24],
      button: "Primary",
      buttons: 0,
      modifiers,
      pointerType: "Mouse",
    },
    {
      type: "PointerMove",
      pointerId: 1,
      position: [40, 30],
      buttons: 0,
      modifiers,
      pointerType: "Mouse",
      pressure: 0.5,
    },
    { type: "PointerLeave", pointerId: 1 },
  ]);
  expect(times.every((time) => Number.isFinite(time))).toBe(true);
});

test("t11 buttons and pointer types are mapped; the middle button never autoscrolls", () => {
  const middle = pointer("pointerdown", { button: 1, x: 0, y: 0, pointerType: "pen" });
  expect(middle.defaultPrevented).toBe(true);
  const mouse = new MouseEvent("mousedown", { button: 1, cancelable: true });
  layer.dispatchEvent(mouse);
  expect(mouse.defaultPrevented).toBe(true);
  pointer("pointerdown", { pointerId: 2, button: 2, x: 0, y: 0 });
  pointer("pointerdown", { pointerId: 3, button: 4, x: 0, y: 0, pointerType: "other" });
  expect(sent.map((event) => (event.type === "PointerDown" ? event.button : null))).toEqual([
    "Middle",
    "Secondary",
    "Other",
  ]);
  expect(sent.map((event) => (event.type === "PointerDown" ? event.pointerType : null))).toEqual([
    "Pen",
    "Mouse",
    "Mouse",
  ]);
});

test("t11 a browser cancel and a lost capture while down are sent as PointerCancel", () => {
  // FR-2.
  pointer("pointerdown", { x: 0, y: 0 });
  pointer("pointercancel", { x: 0, y: 0 });
  pointer("pointerdown", { pointerId: 2, x: 0, y: 0 });
  pointer("lostpointercapture", { pointerId: 2, x: 0, y: 0 });
  // After a release, the capture's loss cancels nothing.
  pointer("pointerdown", { pointerId: 3, x: 0, y: 0 });
  pointer("pointerup", { pointerId: 3, x: 0, y: 0 });
  pointer("lostpointercapture", { pointerId: 3, x: 0, y: 0 });
  expect(sent.map((event) => event.type)).toEqual([
    "PointerDown",
    "PointerCancel",
    "PointerDown",
    "PointerCancel",
    "PointerDown",
    "PointerUp",
  ]);
  expect(sent[1]).toEqual({ type: "PointerCancel", pointerId: 1 });
  expect(sent[3]).toEqual({ type: "PointerCancel", pointerId: 2 });
});

test("t11 a second touch point cancels the first one's gesture, then two points pan and pinch", () => {
  // FR-3; SPEC-EDT-001 FR-5.
  pointer("pointerdown", { pointerId: 1, pointerType: "touch", x: 10, y: 20 });
  pointer("pointermove", { pointerId: 1, pointerType: "touch", x: 12, y: 20 });
  expect(sent.map((event) => event.type)).toEqual(["PointerDown", "PointerMove"]);
  sent = [];
  pointer("pointerdown", { pointerId: 2, pointerType: "touch", x: 112, y: 20 });
  pointer("pointermove", { pointerId: 2, pointerType: "touch", x: 212, y: 20 });
  expect(sent).toEqual([
    { type: "PointerCancel", pointerId: 1 },
    { type: "Pan", delta: [50, 0] },
    { type: "Pinch", scale: 2, center: [102, 0] },
  ]);
  // The remaining point of the pair is not a new gesture.
  pointer("pointerup", { pointerId: 2, pointerType: "touch", x: 212, y: 20 });
  pointer("pointermove", { pointerId: 1, pointerType: "touch", x: 0, y: 0 });
  pointer("pointerup", { pointerId: 1, pointerType: "touch", x: 0, y: 0 });
  pointer("pointerleave", { pointerId: 1, pointerType: "touch", x: 0, y: 0 });
  expect(sent).toHaveLength(3);
});

/** A key event of `code` and `key` on `target`; returns it. */
function keyEvent(
  type: "keydown" | "keyup",
  code: string,
  keyName: string,
  target: EventTarget = document.body,
  init: KeyboardEventInit = {},
): Event {
  const event = new KeyboardEvent(type, {
    code,
    key: keyName,
    bubbles: true,
    cancelable: true,
    ...init,
  });
  target.dispatchEvent(event);
  return event;
}

test("t11 keys reach the engine by the routing rules", () => {
  // FR-4.
  const field = document.createElement("input");
  const button = document.createElement("button");
  document.body.append(field, button);
  const keys = () =>
    sent.map((event) =>
      event.type === "KeyDown" || event.type === "KeyUp" ? `${event.type} ${event.code}` : null,
    );

  // Space: not in a text field or on a control it activates; held, it scrolls nothing.
  expect(keyEvent("keydown", "Space", " ", field).defaultPrevented).toBe(false);
  expect(keyEvent("keydown", "Space", " ", button).defaultPrevented).toBe(false);
  expect(sent).toEqual([]);
  expect(keyEvent("keydown", "Space", " ").defaultPrevented).toBe(true);
  // Released anywhere, so the engine never keeps it held.
  keyEvent("keyup", "Space", " ", field);
  expect(keys()).toEqual(["KeyDown Space", "KeyUp Space"]);
  sent = [];

  // Modifiers: not while typing.
  keyEvent("keydown", "ShiftLeft", "Shift", field, { shiftKey: true });
  keyEvent("keydown", "ShiftLeft", "Shift", document.body, { shiftKey: true });
  keyEvent("keyup", "ShiftLeft", "Shift", field);
  expect(sent[0]).toEqual({
    type: "KeyDown",
    key: "Shift",
    code: "ShiftLeft",
    modifiers: { shift: true, alt: false, mod: false },
    repeat: false,
  });
  expect(keys()).toEqual(["KeyDown ShiftLeft", "KeyUp ShiftLeft"]);
  sent = [];

  // Other keys: only on the focused canvas, and not those a shortcut handled.
  keyEvent("keydown", "KeyX", "x", button);
  keyEvent("keydown", "KeyX", "x", layer);
  const handled = (event: Event) => {
    event.preventDefault();
  };
  document.addEventListener("keydown", handled);
  keyEvent("keydown", "KeyH", "h", layer);
  document.removeEventListener("keydown", handled);
  expect(keys()).toEqual(["KeyDown KeyX"]);
  sent = [];

  // Escape: anywhere while a pointer is down on the canvas.
  keyEvent("keydown", "Escape", "Escape", button);
  expect(sent).toEqual([]);
  pointer("pointerdown", { x: 0, y: 0 });
  expect(keyEvent("keydown", "Escape", "Escape", button).defaultPrevented).toBe(true);
  expect(keys().at(-1)).toBe("KeyDown Escape");
  field.remove();
  button.remove();
});

test("SPEC-EDT-002 T-11: Tab on the canvas reaches the engine only with a selection", () => {
  // With nothing selected, Tab moves focus on as usual and the engine never sees it.
  expect(keyEvent("keydown", "Tab", "Tab", layer).defaultPrevented).toBe(false);
  expect(sent).toEqual([]);
  selectionEmpty = false;
  expect(keyEvent("keydown", "Tab", "Tab", layer, { shiftKey: true }).defaultPrevented).toBe(true);
  expect(sent.map((event) => event.type)).toEqual(["KeyDown"]);
});

test("t11 the window losing focus is sent as Blur", () => {
  // FR-5.
  window.dispatchEvent(new FocusEvent("blur"));
  expect(sent).toEqual([{ type: "Blur" }]);
});

test("t11 the canvas shows the engine's cursor", () => {
  // FR-6.
  const initial: ToolState = { tools: [], active: "", current: "", cursor: "grab", locked: false };
  const tool = createStore(() => ({ revision: 0, state: initial }));
  const stopCursor = connectCursor(layer, tool);
  expect(layer.style.cursor).toBe("grab");
  tool.setState({ revision: 1, state: { ...tool.getState().state, cursor: "grabbing" } });
  expect(layer.style.cursor).toBe("grabbing");
  tool.setState({ revision: 1, state: { ...tool.getState().state, cursor: "nwse-resize" } });
  expect(layer.style.cursor).toBe("nwse-resize");
  tool.setState({ revision: 1, state: { ...tool.getState().state, cursor: "rotate" } });
  expect(layer.style.cursor).toContain("crosshair");
  stopCursor();
  expect(layer.style.cursor).toBe("");
  tool.setState({ revision: 2, state: { ...tool.getState().state, cursor: "grab" } });
  expect(layer.style.cursor).toBe("");
});

test("disconnecting removes the listeners", () => {
  stop();
  layer.dispatchEvent(new WheelEvent("wheel", { deltaY: 100, cancelable: true }));
  keyEvent("keydown", "Space", " ");
  pointer("pointerdown", { x: 0, y: 0 });
  expect(sent).toEqual([]);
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
  // With a selection they nudge it (SPEC-EDT-002 FR-29): sent to the engine, nothing scrolls.
  expect(press("ArrowRight")).toBe(false);
  expect(sent.map((event) => event.type)).toEqual(["KeyDown"]);
  expect(nudges).toBe(1);
  press("ArrowRight", { ctrlKey: true });
  expect(nudges).toBe(1);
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
