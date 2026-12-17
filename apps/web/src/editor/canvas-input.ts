// The canvas host's input (SPEC-EDT-001 section 5, FR-4, FR-5, FR-11, TR-2, TR-3; SPEC-EDT-003
// FR-1 – FR-6, TR-2): wheel, pinch and two-finger pans over the canvas become normalized
// `input` messages; pointer and key events are forwarded raw, and the engine's gesture
// recognizer and tools interpret them (the hand tool pans with Space and the middle
// button); the panning keys on the focused canvas become `PanBy` commands; the canvas
// shows the cursor the engine reports. Listeners sit directly on the canvas's container,
// outside React. The browser's own page zoom, scrolling, overscroll and swipe gestures are
// suppressed over the canvas.

import type {
  Cursor,
  EngineClient,
  InputEvent,
  Modifiers,
  PointerButton,
  PointerType,
  ToolState,
} from "@chromavel/engine-client";

import { isTextField } from "../commands/shortcuts";

/** The wheel event fields the normalization reads. */
export interface WheelLike {
  deltaX: number;
  deltaY: number;
  deltaMode: number;
  clientX: number;
  clientY: number;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
}

/** Lines per page of a page-mode wheel event. */
const LINES_PER_PAGE = 20;

/**
 * A wheel event as the engine's `Wheel` input: line and page deltas become lines; a
 * pixel delta that is a whole multiple of 50 or more, vertical only, is a mouse-wheel
 * notch (Chromium reports 100 or 120 px) and becomes 3 lines per 100 px; other pixel
 * deltas, from trackpads, stay pixels. The zoom modifier is Ctrl, or Cmd on Apple
 * platforms; a trackpad pinch arrives as a wheel with Ctrl in Chromium and Firefox.
 */
export function normalizeWheel(
  event: WheelLike,
  origin: { left: number; top: number },
  applePlatform: boolean,
): Extract<InputEvent, { type: "Wheel" }> {
  const position: [number, number] = [event.clientX - origin.left, event.clientY - origin.top];
  const zoomModifier = event.ctrlKey || (applePlatform && event.metaKey);
  const shift = event.shiftKey;
  const wheel = (delta: [number, number], unit: "Pixels" | "Lines") =>
    ({ type: "Wheel", delta, unit, position, zoomModifier, shift }) as const;
  if (event.deltaMode === 1) return wheel([event.deltaX, event.deltaY], "Lines");
  if (event.deltaMode === 2) {
    return wheel([event.deltaX * LINES_PER_PAGE, event.deltaY * LINES_PER_PAGE], "Lines");
  }
  const notch =
    event.deltaX === 0 && Math.abs(event.deltaY) >= 50 && Math.abs(event.deltaY) % 50 === 0;
  return notch
    ? wheel([0, (event.deltaY / 100) * 3], "Lines")
    : wheel([event.deltaX, event.deltaY], "Pixels");
}

/** Whether Space on a key event's target activates a control (a button, a menu item). */
function activatesControl(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  return (
    target.closest(
      "button, a[href], [role='button'], [role='menuitem'], [role='menuitemcheckbox'], [role='menuitemradio'], [role='option'], [role='tab'], [role='checkbox'], [role='switch'], [role='radio']",
    ) !== null
  );
}

/** Keys that are only modifiers (SPEC-EDT-003 FR-4, FR-11). */
const MODIFIER_KEYS = new Set(["Shift", "Alt", "Control", "Meta"]);

/** A DOM `PointerEvent.button` as the engine's button. */
function pointerButton(button: number): PointerButton {
  if (button === 0) return "Primary";
  if (button === 1) return "Middle";
  if (button === 2) return "Secondary";
  return "Other";
}

/** A DOM `PointerEvent.pointerType` as the engine's; unknown types count as a mouse. */
function pointerType(type: string): PointerType {
  if (type === "touch") return "Touch";
  if (type === "pen") return "Pen";
  return "Mouse";
}

/** An event's time on the clock the engine's host uses (SPEC-EDT-001 section 6). */
function at(event: Event): number {
  return performance.timeOrigin + event.timeStamp;
}

/** Safari's gesture event (`gesturestart`, `gesturechange`), not in the DOM typings. */
interface GestureEventLike extends UIEvent {
  scale: number;
  clientX: number;
  clientY: number;
}

/** Arrow-key pan step in CSS px, and with Shift (FR-11). */
const ARROW_STEP = 40;
const ARROW_STEP_SHIFT = 400;
/** Page Up and Page Down pan by this share of the canvas's height, or width with Shift. */
const PAGE_SHARE = 0.8;

/**
 * The `PanBy` delta of a key pressed on the focused canvas, or null if the key does not
 * pan: arrows when nothing is selected (with a selection they are left to nudging,
 * SPEC-EDT-002), Page Up and Page Down. The page moves opposite to the key, as scrolling
 * does: Right shows what is to the right.
 */
export function keyPan(
  key: { key: string; shiftKey: boolean; ctrlKey: boolean; metaKey: boolean; altKey: boolean },
  size: { width: number; height: number },
  selectionEmpty: boolean,
): [number, number] | null {
  if (key.ctrlKey || key.metaKey || key.altKey) return null;
  const step = key.shiftKey ? ARROW_STEP_SHIFT : ARROW_STEP;
  const arrows: Record<string, [number, number]> = {
    ArrowLeft: [step, 0],
    ArrowRight: [-step, 0],
    ArrowUp: [0, step],
    ArrowDown: [0, -step],
  };
  const arrow = arrows[key.key];
  if (arrow !== undefined) return selectionEmpty ? arrow : null;
  const sign = key.key === "PageUp" ? 1 : key.key === "PageDown" ? -1 : 0;
  if (sign === 0) return null;
  return key.shiftKey ? [sign * PAGE_SHARE * size.width, 0] : [0, sign * PAGE_SHARE * size.height];
}

/** Arrow keys, which nudge the selection when it is not empty (SPEC-EDT-002 FR-29). */
const ARROWS = new Set(["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"]);

/**
 * Forwards wheel, pinch, pointer and key input over `layer` to the engine and suppresses
 * the browser's gestures there; `layer` is the canvas's container and the focusable canvas
 * element. `selectionEmpty` tells whether arrows pan; `onNudge` hears each arrow key sent
 * to the engine to nudge the selection. Returns a function that removes every listener.
 */
export function connectInput(
  layer: HTMLElement,
  client: Pick<EngineClient, "sendInput" | "dispatch">,
  options: {
    applePlatform: boolean;
    selectionEmpty: () => boolean;
    onNudge?: () => void;
    window?: Window;
  },
): () => void {
  const view = options.window ?? window;
  const listeners: [EventTarget, string, EventListener, AddEventListenerOptions][] = [];
  const add = (target: EventTarget, type: string, entry: EventListener, passive: boolean) => {
    const settings = { passive };
    target.addEventListener(type, entry, settings);
    listeners.push([target, type, entry, settings]);
  };
  const listen = <K extends keyof HTMLElementEventMap>(
    target: EventTarget,
    type: K,
    listener: (event: HTMLElementEventMap[K]) => void,
    passive = true,
  ) => {
    add(
      target,
      type,
      (event) => {
        listener(event as HTMLElementEventMap[K]);
      },
      passive,
    );
  };
  const gesture = (type: string, listener: (event: GestureEventLike) => void) => {
    add(
      layer,
      type,
      (event) => {
        listener(event as GestureEventLike);
      },
      false,
    );
  };
  const local = (clientX: number, clientY: number): [number, number] => {
    const rect = layer.getBoundingClientRect();
    return [clientX - rect.left, clientY - rect.top];
  };

  // Wheel: never scrolls or zooms the page over the canvas (TR-2).
  listen(
    layer,
    "wheel",
    (event) => {
      event.preventDefault();
      client.sendInput(
        normalizeWheel(event, layer.getBoundingClientRect(), options.applePlatform),
        at(event),
      );
    },
    false,
  );

  // Panning keys on the focused canvas (FR-11).
  listen(
    layer,
    "keydown",
    (event) => {
      if (event.target !== layer) return;
      const rect = layer.getBoundingClientRect();
      const delta = keyPan(event, rect, options.selectionEmpty());
      if (delta === null) return;
      event.preventDefault();
      client.dispatch({ type: "PanBy", delta }).catch(() => undefined);
    },
    false,
  );

  // Safari's trackpad pinch: scales relative to the gesture's start, sent relative to the
  // previous event.
  let gestureScale = 1;
  gesture("gesturestart", (event) => {
    event.preventDefault();
    gestureScale = 1;
  });
  gesture("gesturechange", (event) => {
    event.preventDefault();
    if (!(event.scale > 0) || !(gestureScale > 0)) return;
    client.sendInput(
      {
        type: "Pinch",
        scale: event.scale / gestureScale,
        center: local(event.clientX, event.clientY),
      },
      at(event),
    );
    gestureScale = event.scale;
  });
  gesture("gestureend", (event) => {
    event.preventDefault();
  });

  // The pointers whose press the engine has seen and whose release it has not.
  const forwarded = new Set<number>();
  const modifiers = (event: MouseEvent | KeyboardEvent): Modifiers => ({
    shift: event.shiftKey,
    alt: event.altKey,
    mod: event.ctrlKey || (options.applePlatform && event.metaKey),
  });

  // Keys the engine's tools interpret (SPEC-EDT-003 FR-4). This listener is on the window,
  // after the shortcut handler on the document, so a key a shortcut handled arrives with
  // its default prevented. Releases of Space and modifiers always reach the engine, so that
  // it never keeps a key held that the user let go of in a text field.
  const forwardKey = (event: KeyboardEvent, down: boolean) => {
    const typing = isTextField(event.target);
    const space = event.code === "Space";
    const modifier = MODIFIER_KEYS.has(event.key);
    let forward: boolean;
    if (space) forward = !down || (!typing && !activatesControl(event.target));
    else if (modifier) forward = !down || !typing;
    else if (event.key === "Escape" && forwarded.size > 0) forward = true;
    else forward = event.target === layer && !event.defaultPrevented;
    // Tab moves through the selection, and moves focus on when nothing is selected, so the
    // canvas never traps focus (SPEC-EDT-002 FR-12).
    if (forward && down && event.key === "Tab") {
      if (options.selectionEmpty()) return;
      event.preventDefault();
    }
    // With a selection, arrows nudge it (SPEC-EDT-002 FR-29) rather than scroll anything.
    const nudge =
      forward &&
      down &&
      ARROWS.has(event.key) &&
      !event.ctrlKey &&
      !event.metaKey &&
      !event.altKey &&
      !options.selectionEmpty();
    if (nudge) event.preventDefault();
    if (!forward) return;
    // Holding Space must not scroll whatever has focus; Escape mid-drag belongs to the tool.
    if (down && (space || event.key === "Escape")) event.preventDefault();
    const keyFields = { key: event.key, code: event.code, modifiers: modifiers(event) };
    client.sendInput(
      down
        ? { type: "KeyDown", ...keyFields, repeat: event.repeat }
        : { type: "KeyUp", ...keyFields },
      at(event),
    );
    if (nudge) options.onNudge?.();
  };
  listen(
    view,
    "keydown",
    (event) => {
      forwardKey(event, true);
    },
    false,
  );
  listen(view, "keyup", (event) => {
    forwardKey(event, false);
  });
  // FR-5: the engine releases every held key.
  listen(view, "blur", (event) => {
    client.sendInput({ type: "Blur" }, at(event));
  });

  // Pointers (FR-1 – FR-3): a second touch point cancels the first one's gesture, and two
  // touch points pan and pinch (SPEC-EDT-001 FR-5).
  const touches = new Map<number, [number, number]>();
  const touchFrame = (): { center: [number, number]; distance: number } | null => {
    const points = [...touches.values()];
    const [a, b] = points;
    if (points.length !== 2 || a === undefined || b === undefined) return null;
    return {
      center: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2],
      distance: Math.hypot(a[0] - b[0], a[1] - b[1]),
    };
  };
  const capture = (pointerId: number) => {
    try {
      layer.setPointerCapture(pointerId);
    } catch {
      // The pointer is already gone; its `pointerup` ends the gesture.
    }
  };
  const fields = (event: PointerEvent) => ({
    pointerId: event.pointerId,
    position: local(event.clientX, event.clientY),
    buttons: event.buttons,
    modifiers: modifiers(event),
    pointerType: pointerType(event.pointerType),
  });
  const cancel = (pointerId: number, event: Event) => {
    if (!forwarded.delete(pointerId)) return;
    client.sendInput({ type: "PointerCancel", pointerId }, at(event));
  };
  listen(
    layer,
    "pointerdown",
    (event) => {
      // Stops the middle button's autoscroll and text selection.
      if (event.button === 1) event.preventDefault();
      // Escape and tool keys reach the engine after a press on the canvas.
      if (document.activeElement !== layer) layer.focus({ preventScroll: true });
      capture(event.pointerId);
      if (event.pointerType === "touch") {
        touches.set(event.pointerId, local(event.clientX, event.clientY));
        if (touches.size > 1) {
          for (const pointerId of [...forwarded]) cancel(pointerId, event);
          return;
        }
      }
      forwarded.add(event.pointerId);
      client.sendInput(
        {
          type: "PointerDown",
          ...fields(event),
          button: pointerButton(event.button),
          pressure: event.pressure,
        },
        at(event),
      );
    },
    false,
  );
  listen(layer, "pointermove", (event) => {
    if (event.pointerType === "touch") {
      if (!touches.has(event.pointerId)) return;
      const before = touchFrame();
      touches.set(event.pointerId, local(event.clientX, event.clientY));
      const after = touchFrame();
      if (before !== null && after !== null) {
        client.sendInput(
          {
            type: "Pan",
            delta: [after.center[0] - before.center[0], after.center[1] - before.center[1]],
          },
          at(event),
        );
        if (before.distance > 0 && after.distance > 0 && after.distance !== before.distance) {
          client.sendInput(
            { type: "Pinch", scale: after.distance / before.distance, center: after.center },
            at(event),
          );
        }
        return;
      }
      if (!forwarded.has(event.pointerId)) return;
    }
    // One message per browser event, with the positions it folds in (TR-2).
    // Browsers without coalesced events (and jsdom) lack the method.
    const coalesced = ("getCoalescedEvents" in event ? event.getCoalescedEvents() : [])
      .slice(0, -1)
      .map((earlier) => local(earlier.clientX, earlier.clientY));
    client.sendInput(
      {
        type: "PointerMove",
        ...fields(event),
        pressure: event.pressure,
        ...(coalesced.length > 0 ? { coalesced } : {}),
      },
      at(event),
    );
  });
  listen(layer, "pointerup", (event) => {
    touches.delete(event.pointerId);
    const pressed = forwarded.delete(event.pointerId);
    if (!pressed && event.pointerType === "touch") return;
    client.sendInput(
      { type: "PointerUp", ...fields(event), button: pointerButton(event.button) },
      at(event),
    );
  });
  listen(layer, "pointercancel", (event) => {
    touches.delete(event.pointerId);
    cancel(event.pointerId, event);
  });
  // Capture lost while the pointer is down (a window switch, the element removed): after a
  // release, `pointerup` has already ended it.
  listen(layer, "lostpointercapture", (event) => {
    touches.delete(event.pointerId);
    cancel(event.pointerId, event);
  });
  listen(layer, "pointerleave", (event) => {
    if (event.pointerType === "touch") return;
    client.sendInput({ type: "PointerLeave", pointerId: event.pointerId }, at(event));
  });
  // Firefox and Chromium on Windows start autoscroll on the middle button's mousedown.
  listen(
    layer,
    "mousedown",
    (event) => {
      if (event.button === 1) event.preventDefault();
    },
    false,
  );

  return () => {
    for (const [target, type, listener, settings] of listeners) {
      target.removeEventListener(type, listener, settings);
    }
  };
}

/** The parts of a view-model store the cursor reads. */
export interface ToolStore {
  getState: () => { state: ToolState };
  subscribe: (listener: (value: { state: ToolState }) => void) => () => void;
}

/**
 * The rotation cursor (SPEC-EDT-002 FR-28), which CSS does not name: a curved double
 * arrow, black with a white outline, hot spot in the middle; a crosshair where image
 * cursors are not supported.
 */
export const ROTATE_CURSOR = `url("data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">' +
    '<g fill="none" stroke-linecap="round" stroke-linejoin="round">' +
    '<path d="M6 15a7 7 0 0 1 12-6M18 9V4.5M18 9h-4.5M18 9a7 7 0 0 1-12 6M6 15v4.5M6 15h4.5" stroke="#fff" stroke-width="4"/>' +
    '<path d="M6 15a7 7 0 0 1 12-6M18 9V4.5M18 9h-4.5M18 9a7 7 0 0 1-12 6M6 15v4.5M6 15h4.5" stroke="#000" stroke-width="1.75"/>' +
    "</g></svg>",
)}") 12 12, crosshair`;

/**
 * Shows the cursor of the engine's tool in charge on `layer` (SPEC-EDT-003 FR-6); the
 * names are CSS cursor values, except `rotate`, drawn as {@link ROTATE_CURSOR}. Returns a
 * function that stops following it.
 */
export function connectCursor(layer: HTMLElement, tool: ToolStore): () => void {
  const apply = (cursor: Cursor) => {
    layer.style.cursor = cursor === "rotate" ? ROTATE_CURSOR : cursor;
  };
  apply(tool.getState().state.cursor);
  const unsubscribe = tool.subscribe((value) => {
    apply(value.state.cursor);
  });
  return () => {
    unsubscribe();
    layer.style.removeProperty("cursor");
  };
}
