// The canvas host's input (SPEC-EDT-001 section 5, FR-4, FR-5, FR-11, TR-2, TR-3): wheel,
// pinch and pan drags over the canvas become normalized `input` messages, which the engine
// interprets; the panning keys on the focused canvas become `PanBy` commands.
// Listeners sit directly on the canvas's container, outside React. The browser's own page
// zoom, scrolling, overscroll and swipe gestures are suppressed over the canvas. In M3.1
// the host decides that a drag pans (Space held, the middle button, two touch points); from
// M3.2 the tool pipeline receives the pointer events (SPEC-EDT-003).

import type { EngineClient, InputEvent } from "@chromavel/engine-client";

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

/**
 * Forwards wheel, pinch, pan-drag and panning-key input over `layer` to the engine and
 * suppresses the browser's gestures there; `layer` is the canvas's container and the
 * focusable canvas element. `selectionEmpty` tells whether arrows pan. Sets `data-pan` on it to
 * `ready` while Space is held and `active` during a pan drag, for the hand cursors.
 * Returns a function that removes every listener.
 */
export function connectInput(
  layer: HTMLElement,
  client: Pick<EngineClient, "sendInput" | "dispatch">,
  options: { applePlatform: boolean; selectionEmpty: () => boolean; window?: Window },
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

  // Space held: the next primary-button drag pans. A pan drag follows one pointer.
  let spaceHeld = false;
  let drag: { pointerId: number; x: number; y: number } | null = null;
  const setPan = (state: "ready" | "active" | null) => {
    if (state === null) delete layer.dataset.pan;
    else layer.dataset.pan = state;
  };
  listen(
    view,
    "keydown",
    (event) => {
      if (event.code !== "Space" || isTextField(event.target) || activatesControl(event.target)) {
        return;
      }
      // Holding Space must not scroll whatever has focus.
      event.preventDefault();
      if (spaceHeld) return;
      spaceHeld = true;
      if (drag === null) setPan("ready");
    },
    false,
  );
  const releaseSpace = () => {
    spaceHeld = false;
    // A drag that started with Space pans until the pointer is released.
    if (drag === null) setPan(null);
  };
  listen(view, "keyup", (event) => {
    if (event.code === "Space") releaseSpace();
  });
  listen(view, "blur", releaseSpace);

  // Pan drags: one pointer with Space or the middle button; two touch points pan and pinch.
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
      // The pointer is already gone; its `pointerup` ends the drag.
    }
  };
  listen(
    layer,
    "pointerdown",
    (event) => {
      if (event.pointerType === "touch") {
        touches.set(event.pointerId, local(event.clientX, event.clientY));
        capture(event.pointerId);
        return;
      }
      const panButton = event.button === 1 || (event.button === 0 && spaceHeld);
      if (!panButton || drag !== null) return;
      // Stops the middle button's autoscroll and text selection.
      event.preventDefault();
      drag = { pointerId: event.pointerId, x: event.clientX, y: event.clientY };
      capture(event.pointerId);
      setPan("active");
    },
    false,
  );
  listen(layer, "pointermove", (event) => {
    if (event.pointerType === "touch" && touches.has(event.pointerId)) {
      const before = touchFrame();
      touches.set(event.pointerId, local(event.clientX, event.clientY));
      const after = touchFrame();
      if (before === null || after === null) return;
      client.sendInput(
        {
          type: "Pan",
          delta: [after.center[0] - before.center[0], after.center[1] - before.center[1]],
        },
        at(event),
      );
      if (before.distance > 0 && after.distance > 0 && after.distance !== before.distance) {
        client.sendInput(
          {
            type: "Pinch",
            scale: after.distance / before.distance,
            center: after.center,
          },
          at(event),
        );
      }
      return;
    }
    if (drag?.pointerId !== event.pointerId) return;
    const delta: [number, number] = [event.clientX - drag.x, event.clientY - drag.y];
    drag.x = event.clientX;
    drag.y = event.clientY;
    if (delta[0] !== 0 || delta[1] !== 0) client.sendInput({ type: "Pan", delta }, at(event));
  });
  const end = (event: PointerEvent) => {
    touches.delete(event.pointerId);
    if (drag?.pointerId !== event.pointerId) return;
    drag = null;
    setPan(spaceHeld ? "ready" : null);
  };
  listen(layer, "pointerup", end);
  listen(layer, "pointercancel", end);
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
    setPan(null);
  };
}
