// The text-input proxy (SPEC-TYP-002 section 8, ADR-025): while the engine edits a text
// node (`Tool.textInput`), a hidden `textarea` inside the canvas layer holds keyboard
// focus at the caret, so that the browser, the input method and assistive technology see
// a text field. It mirrors the engine's content and selection; what the user types,
// deletes, composes, cuts and pastes is cancelled where the browser allows and sent to
// the engine as `TextInput`, `TextDelete`, `Composition` and `CompositionEnd` input, and
// navigation keys as `KeyDown`. The engine stays the only editor of the document: the
// proxy's own value is display state, overwritten by the next `textInput`.

import type {
  Command,
  EngineClient,
  InputEvent,
  Modifiers,
  TextInputState,
  TextUnit,
  ToolState,
} from "@chromavel/engine-client";

import { t } from "../i18n/messages";

/** The parts of the tool view-model store the proxy reads. */
export interface ToolModel {
  getState: () => { state: ToolState };
  subscribe: (listener: (value: { state: ToolState }) => void) => () => void;
}

/** Deletions by `beforeinput` type (section 8). */
const DELETIONS: Record<string, [TextUnit, boolean]> = {
  deleteContentBackward: ["grapheme", false],
  deleteContentForward: ["grapheme", true],
  deleteWordBackward: ["word", false],
  deleteWordForward: ["word", true],
  deleteSoftLineBackward: ["line", false],
  deleteSoftLineForward: ["line", true],
  deleteHardLineBackward: ["line", false],
  deleteHardLineForward: ["line", true],
};

/** Input types the proxy cancels without sending: the clipboard events handle paste and
 * cut; dragging text inside the proxy is not supported. */
const IGNORED = new Set(["insertFromPaste", "insertFromDrop", "deleteByCut", "deleteByDrag"]);

/** Keys sent to the engine as `KeyDown` (FR-15, FR-17); `Escape` ends editing (FR-9). */
const ENGINE_KEYS = new Set([
  "ArrowLeft",
  "ArrowRight",
  "ArrowUp",
  "ArrowDown",
  "Home",
  "End",
  "PageUp",
  "PageDown",
  "Escape",
]);

/**
 * What a `beforeinput` of `inputType` with `data` sends, or null if it sends nothing;
 * `undefined` for an input type the proxy leaves to the browser (composition).
 */
export function mapBeforeInput(
  inputType: string,
  data: string | null,
): InputEvent | Command | null | undefined {
  switch (inputType) {
    case "insertText":
    case "insertReplacementText":
      return data === null || data === "" ? null : { type: "TextInput", text: data };
    case "insertLineBreak":
    case "insertParagraph":
      return { type: "TextInput", text: "\n" };
    case "historyUndo":
      return { type: "Undo" };
    case "historyRedo":
      return { type: "Redo" };
  }
  const deletion = DELETIONS[inputType];
  if (deletion !== undefined) {
    const [unit, forward] = deletion;
    return { type: "TextDelete", unit, forward };
  }
  if (IGNORED.has(inputType)) return null;
  if (inputType.startsWith("insertComposition") || inputType === "deleteCompositionText") {
    return undefined;
  }
  return null;
}

/** Whether `value` is a command rather than an input event. */
function isCommand(value: InputEvent | Command): value is Command {
  return value.type === "Undo" || value.type === "Redo";
}

/** The selected text of a text being edited: its UTF-16 range of `content`. */
export function selected(state: TextInputState): string {
  const start = Math.min(state.anchor, state.focus);
  const end = Math.max(state.anchor, state.focus);
  return state.content.slice(start, end);
}

/** An event's time on the clock the engine's host uses (SPEC-EDT-001 section 6). */
function at(event: Event): number {
  return performance.timeOrigin + event.timeStamp;
}

/**
 * Shows the proxy inside `layer`, the canvas's container, while the engine edits text.
 * `className` styles the `textarea`. Returns a function that removes it and its listeners.
 */
export function connectTextProxy(
  layer: HTMLElement,
  client: Pick<EngineClient, "sendInput" | "dispatch">,
  tool: ToolModel,
  options: { applePlatform: boolean; className?: string },
): () => void {
  const proxy = document.createElement("textarea");
  proxy.className = options.className ?? "";
  proxy.setAttribute("autocapitalize", "off");
  proxy.setAttribute("autocomplete", "off");
  proxy.setAttribute("autocorrect", "off");
  proxy.spellcheck = false;
  proxy.dataset.testid = "text-proxy";
  proxy.style.position = "absolute";
  proxy.style.fontSize = "16px";
  let state: TextInputState | undefined;
  let composing = false;

  const send = (event: InputEvent, time: number) => {
    client.sendInput(event, time);
  };
  const dispatch = (command: Command) => {
    client.dispatch(command).catch(() => undefined);
  };

  /** Sets the proxy's value, selection and position from the engine's state. */
  const mirror = () => {
    if (state === undefined || composing) return;
    if (proxy.value !== state.content) proxy.value = state.content;
    const start = Math.min(state.anchor, state.focus);
    const end = Math.max(state.anchor, state.focus);
    const direction = state.focus < state.anchor ? "backward" : "forward";
    if (
      proxy.selectionStart !== start ||
      proxy.selectionEnd !== end ||
      proxy.selectionDirection !== direction
    ) {
      proxy.setSelectionRange(start, end, direction);
    }
    const [x, y, width, height] = state.caret;
    const bounds = layer.getBoundingClientRect();
    const clamp = (value: number, limit: number) =>
      Math.min(Math.max(value, 0), Math.max(limit - 1, 0));
    proxy.style.left = `${String(clamp(x, bounds.width))}px`;
    proxy.style.top = `${String(clamp(y, bounds.height))}px`;
    proxy.style.width = `${String(Math.max(width, 1))}px`;
    proxy.style.height = `${String(Math.max(height, 1))}px`;
  };

  const update = (next: TextInputState | undefined) => {
    const previous = state;
    state = next;
    if (next === undefined) {
      if (previous === undefined) return;
      composing = false;
      const focused = document.activeElement === proxy;
      proxy.remove();
      if (focused) layer.focus({ preventScroll: true });
      return;
    }
    proxy.setAttribute("aria-label", t("editor.text.proxy", { name: next.name }));
    if (previous?.node !== next.node || !proxy.isConnected) {
      layer.append(proxy);
      mirror();
      proxy.focus({ preventScroll: true });
      return;
    }
    mirror();
  };

  const listeners: [EventTarget, string, EventListener][] = [];
  const on = <K extends keyof HTMLElementEventMap>(
    target: EventTarget,
    type: K,
    listener: (event: HTMLElementEventMap[K]) => void,
  ) => {
    const entry: EventListener = (event) => {
      listener(event as HTMLElementEventMap[K]);
    };
    target.addEventListener(type, entry);
    listeners.push([target, type, entry]);
  };

  on(proxy, "beforeinput", (event) => {
    const mapped = mapBeforeInput(
      event.inputType,
      event.data ?? event.dataTransfer?.getData("text/plain") ?? null,
    );
    if (mapped === undefined) return;
    event.preventDefault();
    if (mapped === null) return;
    if (isCommand(mapped)) dispatch(mapped);
    else send(mapped, at(event));
  });
  // Browsers that cannot cancel an input (some composition and autocorrect paths) changed
  // the value already: the next `textInput` restores the mirror.
  on(proxy, "input", () => {
    if (!composing) mirror();
  });
  on(proxy, "compositionstart", () => {
    composing = true;
  });
  on(proxy, "compositionupdate", (event) => {
    send({ type: "Composition", text: event.data }, at(event));
  });
  on(proxy, "compositionend", (event) => {
    send({ type: "CompositionEnd", text: event.data }, at(event));
    composing = false;
    mirror();
  });
  on(proxy, "keydown", (event) => {
    // Keys of the input method belong to it (section 8).
    if (event.isComposing || event.key === "Process") return;
    const command = event.metaKey || event.ctrlKey;
    const mod = event.ctrlKey || (options.applePlatform && event.metaKey);
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    if (mod && key === "z") {
      event.preventDefault();
      dispatch({ type: event.shiftKey ? "Redo" : "Undo" });
      return;
    }
    if (!options.applePlatform && event.ctrlKey && key === "y") {
      event.preventDefault();
      dispatch({ type: "Redo" });
      return;
    }
    const selectAll = mod && key === "a";
    if (!ENGINE_KEYS.has(event.key) && !selectAll) return;
    event.preventDefault();
    // The canvas's own key handlers must not pan or nudge as well.
    event.stopPropagation();
    const modifiers: Modifiers = {
      shift: event.shiftKey,
      alt: event.altKey,
      mod: options.applePlatform ? command : event.ctrlKey,
    };
    send(
      { type: "KeyDown", key: event.key, code: event.code, modifiers, repeat: event.repeat },
      at(event),
    );
  });
  on(proxy, "copy", (event) => {
    if (state === undefined) return;
    event.preventDefault();
    event.clipboardData?.setData("text/plain", selected(state));
  });
  on(proxy, "cut", (event) => {
    if (state === undefined) return;
    event.preventDefault();
    const text = selected(state);
    if (text === "") return;
    event.clipboardData?.setData("text/plain", text);
    send({ type: "TextDelete", unit: "grapheme", forward: false }, at(event));
  });
  on(proxy, "paste", (event) => {
    event.preventDefault();
    // The canvas's image paste ignores text fields (SPEC-EDT-004 FR-22).
    event.stopPropagation();
    const text = event.clipboardData?.getData("text/plain") ?? "";
    if (text !== "") send({ type: "TextInput", text }, at(event));
  });
  // A press on the canvas while editing continues gives focus back to the proxy; the
  // canvas's own handler, registered before, has focused the canvas.
  on(layer, "pointerdown", () => {
    if (state !== undefined) proxy.focus({ preventScroll: true });
  });

  update(tool.getState().state.textInput);
  const unsubscribe = tool.subscribe((value) => {
    update(value.state.textInput);
  });
  return () => {
    unsubscribe();
    for (const [target, type, listener] of listeners) {
      target.removeEventListener(type, listener);
    }
    proxy.remove();
  };
}
