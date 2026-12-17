// @vitest-environment jsdom
// SPEC-TYP-002 T-12: the text-input proxy's `beforeinput` mapping, composition, key
// routing, clipboard, mirror and position, and Undo and Redo shortcuts.

import type {
  Command,
  CommandOutcome,
  InputEvent,
  TextInputState,
  ToolState,
} from "@chromavel/engine-client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { connectTextProxy, mapBeforeInput } from "./text-proxy";

let layer: HTMLElement;
let sent: InputEvent[];
let dispatched: Command[];
let listeners: ((value: { state: ToolState }) => void)[];
let current: ToolState;
let stop: () => void;

const BASE: ToolState = {
  tools: ["chromavel.tool.select"],
  active: "chromavel.tool.select",
  current: "chromavel.tool.select",
  cursor: "default",
  locked: false,
};

function editing(fields: Partial<TextInputState> = {}): TextInputState {
  return {
    node: "n1",
    name: "Title",
    content: "Hello world",
    anchor: 5,
    focus: 5,
    caret: [40, 30, 1, 20],
    ...fields,
  };
}

function publish(textInput: TextInputState | undefined) {
  current = textInput === undefined ? BASE : { ...BASE, textInput };
  for (const listener of listeners) listener({ state: current });
}

function connect(applePlatform: boolean) {
  stop = connectTextProxy(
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
    {
      getState: () => ({ state: current }),
      subscribe: (listener) => {
        listeners.push(listener);
        return () => {
          listeners = listeners.filter((entry) => entry !== listener);
        };
      },
    },
    { applePlatform, className: "proxy" },
  );
}

function proxy(): HTMLTextAreaElement {
  const element = layer.querySelector("textarea");
  if (element === null) throw new Error("no proxy");
  return element;
}

beforeEach(() => {
  layer = document.createElement("div");
  layer.tabIndex = 0;
  document.body.append(layer);
  vi.spyOn(layer, "getBoundingClientRect").mockReturnValue({
    left: 0,
    top: 0,
    width: 500,
    height: 300,
  } as DOMRect);
  sent = [];
  dispatched = [];
  listeners = [];
  current = BASE;
  connect(false);
});

afterEach(() => {
  stop();
  layer.remove();
  vi.restoreAllMocks();
});

test("beforeinput types map to text input, deletions and history", () => {
  expect(mapBeforeInput("insertText", "a")).toEqual({ type: "TextInput", text: "a" });
  expect(mapBeforeInput("insertReplacementText", "fixed")).toEqual({
    type: "TextInput",
    text: "fixed",
  });
  expect(mapBeforeInput("insertLineBreak", null)).toEqual({ type: "TextInput", text: "\n" });
  expect(mapBeforeInput("insertParagraph", null)).toEqual({ type: "TextInput", text: "\n" });
  expect(mapBeforeInput("deleteContentBackward", null)).toEqual({
    type: "TextDelete",
    unit: "grapheme",
    forward: false,
  });
  expect(mapBeforeInput("deleteWordForward", null)).toEqual({
    type: "TextDelete",
    unit: "word",
    forward: true,
  });
  expect(mapBeforeInput("deleteSoftLineBackward", null)).toEqual({
    type: "TextDelete",
    unit: "line",
    forward: false,
  });
  expect(mapBeforeInput("deleteHardLineForward", null)).toEqual({
    type: "TextDelete",
    unit: "line",
    forward: true,
  });
  expect(mapBeforeInput("historyUndo", null)).toEqual({ type: "Undo" });
  expect(mapBeforeInput("historyRedo", null)).toEqual({ type: "Redo" });
  for (const ignored of ["insertFromPaste", "insertFromDrop", "deleteByCut", "deleteByDrag"]) {
    expect(mapBeforeInput(ignored, "x")).toBeNull();
  }
  expect(mapBeforeInput("insertCompositionText", "に")).toBeUndefined();
  expect(mapBeforeInput("insertText", "")).toBeNull();
});

test("the proxy appears while editing, labeled, focused, mirrored and at the caret", () => {
  expect(layer.querySelector("textarea")).toBeNull();
  publish(editing({ anchor: 8, focus: 2 }));
  const element = proxy();
  expect(element.getAttribute("aria-label")).toBe("Text of Title");
  expect(document.activeElement).toBe(element);
  expect(element.value).toBe("Hello world");
  expect([element.selectionStart, element.selectionEnd, element.selectionDirection]).toEqual([
    2,
    8,
    "backward",
  ]);
  expect([element.style.left, element.style.top, element.style.height]).toEqual([
    "40px",
    "30px",
    "20px",
  ]);
  expect(element.spellcheck).toBe(false);
  expect(element.getAttribute("autocapitalize")).toBe("off");
  // Outside the canvas, the proxy is clamped inside it.
  publish(editing({ caret: [-30, 900, 1, 20] }));
  expect([element.style.left, element.style.top]).toEqual(["0px", "299px"]);
  // Editing ends: the proxy goes and focus returns to the canvas.
  publish(undefined);
  expect(layer.querySelector("textarea")).toBeNull();
  expect(document.activeElement).toBe(layer);
});

test("beforeinput is cancelled and sent", () => {
  publish(editing());
  const typed = new InputEvent("beforeinput", {
    inputType: "insertText",
    data: "x",
    cancelable: true,
  });
  proxy().dispatchEvent(typed);
  expect(typed.defaultPrevented).toBe(true);
  const undo = new InputEvent("beforeinput", { inputType: "historyUndo", cancelable: true });
  proxy().dispatchEvent(undo);
  const composing = new InputEvent("beforeinput", {
    inputType: "insertCompositionText",
    data: "に",
    cancelable: true,
  });
  proxy().dispatchEvent(composing);
  expect(composing.defaultPrevented).toBe(false);
  expect(sent).toEqual([{ type: "TextInput", text: "x" }]);
  expect(dispatched).toEqual([{ type: "Undo" }]);
});

test("composition is sent, and the mirror waits for its end", () => {
  publish(editing());
  const element = proxy();
  element.dispatchEvent(new CompositionEvent("compositionstart", { data: "" }));
  element.dispatchEvent(new CompositionEvent("compositionupdate", { data: "に" }));
  // The engine's preedit arrives; the proxy keeps the input method's own value meanwhile.
  element.value = "Helloに world";
  publish(editing({ content: "Helloに world", composition: [5, 6], anchor: 6, focus: 6 }));
  expect(element.value).toBe("Helloに world");
  // Keys belong to the input method while it composes.
  element.dispatchEvent(
    new KeyboardEvent("keydown", { key: "ArrowLeft", isComposing: true, cancelable: true }),
  );
  element.dispatchEvent(new CompositionEvent("compositionend", { data: "日本" }));
  expect(sent).toEqual([
    { type: "Composition", text: "に" },
    { type: "CompositionEnd", text: "日本" },
  ]);
  publish(editing({ content: "Hello日本 world", anchor: 7, focus: 7 }));
  expect(element.value).toBe("Hello日本 world");
  expect(element.selectionStart).toBe(7);
});

test("navigation keys go to the engine; Undo and Redo shortcuts dispatch", () => {
  publish(editing());
  const element = proxy();
  const key = (init: KeyboardEventInit) => {
    const event = new KeyboardEvent("keydown", { cancelable: true, bubbles: true, ...init });
    element.dispatchEvent(event);
    return event.defaultPrevented;
  };
  const bubbled: string[] = [];
  const listener = (event: KeyboardEvent) => bubbled.push(event.key);
  document.addEventListener("keydown", listener);
  expect(key({ key: "ArrowLeft", code: "ArrowLeft", shiftKey: true })).toBe(true);
  expect(key({ key: "End", code: "End", ctrlKey: true })).toBe(true);
  expect(key({ key: "a", code: "KeyA", ctrlKey: true })).toBe(true);
  expect(key({ key: "Escape", code: "Escape" })).toBe(true);
  // Letters, Tab and Enter are left to the browser (`beforeinput`, focus).
  expect(key({ key: "x", code: "KeyX" })).toBe(false);
  expect(key({ key: "Tab", code: "Tab" })).toBe(false);
  expect(key({ key: "z", code: "KeyZ", ctrlKey: true })).toBe(true);
  expect(key({ key: "Z", code: "KeyZ", ctrlKey: true, shiftKey: true })).toBe(true);
  expect(key({ key: "y", code: "KeyY", ctrlKey: true })).toBe(true);
  document.removeEventListener("keydown", listener);
  const keyDown = (key: string, code: string, shift: boolean, mod: boolean) => ({
    type: "KeyDown",
    key,
    code,
    modifiers: { shift, alt: false, mod },
    repeat: false,
  });
  expect(sent).toEqual([
    keyDown("ArrowLeft", "ArrowLeft", true, false),
    keyDown("End", "End", false, true),
    keyDown("a", "KeyA", false, true),
    keyDown("Escape", "Escape", false, false),
  ]);
  expect(dispatched).toEqual([{ type: "Undo" }, { type: "Redo" }, { type: "Redo" }]);
  // Keys sent to the engine do not reach the canvas's or the document's handlers.
  expect(bubbled).toEqual(["x", "Tab", "z", "Z", "y"]);
});

test("on Apple platforms Cmd is the line and content modifier and Ctrl+Y does nothing", () => {
  stop();
  connect(true);
  publish(editing());
  const element = proxy();
  element.dispatchEvent(
    new KeyboardEvent("keydown", { key: "ArrowRight", code: "ArrowRight", metaKey: true }),
  );
  element.dispatchEvent(
    new KeyboardEvent("keydown", { key: "ArrowRight", code: "ArrowRight", altKey: true }),
  );
  element.dispatchEvent(new KeyboardEvent("keydown", { key: "z", code: "KeyZ", metaKey: true }));
  element.dispatchEvent(new KeyboardEvent("keydown", { key: "y", code: "KeyY", ctrlKey: true }));
  expect(sent.map((event) => (event.type === "KeyDown" ? event.modifiers : null))).toEqual([
    { shift: false, alt: false, mod: true },
    { shift: false, alt: true, mod: false },
  ]);
  expect(dispatched).toEqual([{ type: "Undo" }]);
});

/** A clipboard event; jsdom has no `ClipboardEvent` or `DataTransfer`. */
function clipboard(type: string, text = ""): { event: Event; data: Map<string, string> } {
  const data = new Map<string, string>([["text/plain", text]]);
  const event = new Event(type, { cancelable: true, bubbles: true });
  Object.defineProperty(event, "clipboardData", {
    value: {
      getData: (format: string) => data.get(format) ?? "",
      setData: (format: string, value: string) => data.set(format, value),
    },
  });
  return { event, data };
}

test("copy, cut and paste go through the engine's selection", () => {
  publish(editing({ anchor: 6, focus: 11 }));
  const element = proxy();
  const copy = clipboard("copy");
  element.dispatchEvent(copy.event);
  expect(copy.event.defaultPrevented).toBe(true);
  expect(copy.data.get("text/plain")).toBe("world");
  const cut = clipboard("cut");
  element.dispatchEvent(cut.event);
  expect(cut.data.get("text/plain")).toBe("world");
  const pasted: Event[] = [];
  const listener = (event: Event) => pasted.push(event);
  document.addEventListener("paste", listener);
  const paste = clipboard("paste", "line\r\nbreak");
  element.dispatchEvent(paste.event);
  document.removeEventListener("paste", listener);
  expect(paste.event.defaultPrevented).toBe(true);
  expect(pasted).toEqual([]);
  expect(sent).toEqual([
    { type: "TextDelete", unit: "grapheme", forward: false },
    { type: "TextInput", text: "line\r\nbreak" },
  ]);
});

test("a press on the canvas while editing gives focus back to the proxy", () => {
  publish(editing());
  layer.focus();
  layer.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true }));
  expect(document.activeElement).toBe(proxy());
});
