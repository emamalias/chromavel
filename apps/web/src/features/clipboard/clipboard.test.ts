// @vitest-environment jsdom
// SPEC-EDT-008 T-15 and T-16: copy, cut and paste with a mock engine client and a mock
// system clipboard. T-15: one write with `text/html`, `text/plain` and the picture, started
// before the engine answers; the internal clipboard; the retry without the picture; the
// picture's timeout; a missing or refusing clipboard; cut's `DeleteNodes` after the picture;
// the announcements. T-16: the `paste` event's order of representations and its fallbacks,
// the internal clipboard, "Nothing to paste.", events left to text fields, dialogs and menus;
// the read for commands with its fallbacks and placements; the notice of images left out;
// the text being edited (FR-30).
import {
  type Command,
  createViewModelStores,
  type EngineClient,
  type EngineError,
  EngineRequestError,
  type PastePlacement,
  type Query,
  type QueryResult,
  type TextInputState,
} from "@chromavel/engine-client";
import { toastQueue } from "@chromavel/ui";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { createUiStore } from "../../stores/ui";
import { toCarrier } from "./carrier";
import {
  connectClipboard,
  copySelection,
  pasteContents,
  pasteFromCommand,
  PICTURE_TIMEOUT_MS,
} from "./clipboard";
import { internalClipboard } from "./system-clipboard";

const BYTES = new Uint8Array([123, 125]);
const PICTURE = new Uint8Array([137, 80, 78, 71]);
const FRAGMENT: QueryResult = { type: "Fragment", bytes: BYTES, ids: ["a", "b"], text: "Hello" };

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function rejection(code: string, params?: EngineError["params"]): EngineRequestError {
  return new EngineRequestError({ code, severity: "error", ...(params ? { params } : {}) });
}

interface EngineOptions {
  fragment?: Promise<QueryResult>;
  picture?: Promise<Uint8Array | null>;
  /** Rejections of `Paste` by content type, in order of the calls. */
  pasteErrors?: (EngineRequestError | null)[];
  readOnly?: boolean;
}

function engine(options: EngineOptions = {}) {
  const stores = createViewModelStores();
  stores.documentInfo.setState({
    revision: 1,
    state: { id: "doc", readOnly: options.readOnly ?? false } as never,
  });
  const dispatched: Command[] = [];
  const inputs: unknown[] = [];
  const order: string[] = [];
  const notices: ((event: { notice: EngineError }) => void)[] = [];
  const pasteErrors = [...(options.pasteErrors ?? [])];
  const query = vi.fn((query: Query) => {
    order.push(`query ${query.type}`);
    return options.fragment ?? Promise.resolve(FRAGMENT);
  });
  const renderSelection = vi.fn(() => {
    order.push("renderSelection");
    return options.picture ?? Promise.resolve(PICTURE);
  });
  const client = {
    status: "ready",
    viewModels: stores,
    query,
    dispatch: vi.fn((command: Command) => {
      dispatched.push(command);
      order.push(`dispatch ${command.type}`);
      if (command.type === "Paste") {
        const error = pasteErrors.shift() ?? null;
        if (error !== null) return Promise.reject(error);
        return Promise.resolve({ type: "CommandOutcome", created: ["n1", "n2"] });
      }
      return Promise.resolve({ type: "CommandOutcome", created: [] });
    }),
    renderSelection,
    sendInput: vi.fn((event: unknown) => inputs.push(event)),
    on: vi.fn((type: string, handler: (event: { notice: EngineError }) => void) => {
      if (type === "Notice") notices.push(handler);
      return () => undefined;
    }),
  } as unknown as EngineClient;
  const ui = createUiStore();
  const editText = (state: Partial<TextInputState>) => {
    stores.tool.setState({
      revision: 2,
      state: {
        ...stores.tool.getState().state,
        textInput: {
          node: "t",
          name: "Text",
          content: "",
          anchor: 0,
          focus: 0,
          caret: [0, 0, 1, 10],
          ...state,
        },
      },
    });
  };
  return { client, ui, dispatched, inputs, order, notices, editText, query, renderSelection };
}

// The mock system clipboard: `write` awaits every value as browsers do and rejects when one
// rejects; `rejectPicture` refuses writes that include `image/png`.
let written: Record<string, string | Uint8Array>[];
let writes: number;
let clipboardItems: { types: string[]; getType: (type: string) => Promise<Blob> }[];
let readRefused: boolean;
let rejectPicture: boolean;
let rejectAll: boolean;
let pngSupported: boolean;

class FakeItem {
  static supports = (type: string) => type !== "image/png" || pngSupported;
  constructor(readonly items: Record<string, Promise<Blob>>) {}
}

async function blobValue(blob: Blob): Promise<string | Uint8Array> {
  return blob.type === "image/png" ? new Uint8Array(await blob.arrayBuffer()) : await blob.text();
}

function installClipboard() {
  vi.stubGlobal("ClipboardItem", FakeItem);
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: {
      write: vi.fn(async ([item]: FakeItem[]) => {
        writes += 1;
        const entries = Object.entries(item?.items ?? {});
        const values = await Promise.all(entries.map(([, value]) => value));
        if (rejectAll || (rejectPicture && "image/png" in (item?.items ?? {}))) {
          throw new DOMException("refused", "NotAllowedError");
        }
        const result: Record<string, string | Uint8Array> = {};
        for (const [index, [type]] of entries.entries()) {
          const blob = values[index];
          if (blob !== undefined) result[type] = await blobValue(blob);
        }
        written.push(result);
      }),
      writeText: vi.fn((text: string) => {
        written.push({ "text/plain": text });
        return Promise.resolve();
      }),
      read: vi.fn(() =>
        readRefused
          ? Promise.reject(new DOMException("refused", "NotAllowedError"))
          : Promise.resolve(clipboardItems),
      ),
      readText: vi.fn(async () => {
        if (readRefused) throw new DOMException("refused", "NotAllowedError");
        const item = clipboardItems.find((entry) => entry.types.includes("text/plain"));
        return item === undefined ? "" : (await item.getType("text/plain")).text();
      }),
    },
  });
}

function removeClipboard() {
  vi.unstubAllGlobals();
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: undefined });
}

function item(values: Record<string, string | Blob>) {
  return {
    types: Object.keys(values),
    getType: (type: string) => {
      const value = values[type];
      if (value === undefined) return Promise.reject(new Error("absent"));
      return Promise.resolve(value instanceof Blob ? value : new Blob([value], { type }));
    },
  };
}

function toasts(): string[] {
  return toastQueue.visibleToasts.map((toast) => (toast.content as { title: string }).title);
}

const flush = () => new Promise((resolve) => setTimeout(resolve, 0));

beforeEach(() => {
  written = [];
  writes = 0;
  clipboardItems = [];
  readRefused = false;
  rejectPicture = false;
  rejectAll = false;
  pngSupported = true;
  internalClipboard.clear();
  installClipboard();
});

afterEach(() => {
  vi.useRealTimers();
  removeClipboard();
  for (const toast of toastQueue.visibleToasts) toastQueue.close(toast.key);
  document.body.replaceChildren();
});

// T-15: copy and cut.

test("t15 copy writes the carrier, the text and the picture in one write started at once", async () => {
  const answer = deferred<QueryResult>();
  const { client, ui, renderSelection } = engine({ fragment: answer.promise });
  const done = copySelection(client, ui);
  // The write is started in the user's action, before the engine has answered.
  expect(writes).toBe(1);
  answer.resolve(FRAGMENT);
  await done;
  expect(writes).toBe(1);
  expect(written).toEqual([
    { "text/html": toCarrier(BYTES, "Hello"), "text/plain": "Hello", "image/png": PICTURE },
  ]);
  expect(renderSelection).toHaveBeenCalledWith(4096);
  expect(internalClipboard.get()).toEqual({ bytes: BYTES, text: "Hello" });
  expect(ui.getState().action).toMatchObject({ kind: "copied", count: 2 });
  expect(toasts()).toEqual([]);
});

test("t15 without image/png support the write has no picture", async () => {
  pngSupported = false;
  const { client, ui, renderSelection } = engine();
  await copySelection(client, ui);
  expect(written).toEqual([{ "text/html": toCarrier(BYTES, "Hello"), "text/plain": "Hello" }]);
  expect(renderSelection).not.toHaveBeenCalled();
});

test("t15 a write rejected with the picture is repeated once without it", async () => {
  rejectPicture = true;
  const { client, ui } = engine();
  await copySelection(client, ui);
  expect(writes).toBe(2);
  expect(written).toEqual([{ "text/html": toCarrier(BYTES, "Hello"), "text/plain": "Hello" }]);
  expect(toasts()).toEqual([]);
});

test("t15 no picture, or a picture later than 1,000 ms, is given up", async () => {
  vi.useFakeTimers();
  const { client, ui } = engine({ picture: new Promise(() => undefined) });
  const done = copySelection(client, ui);
  await vi.advanceTimersByTimeAsync(PICTURE_TIMEOUT_MS);
  await done;
  expect(writes).toBe(2);
  expect(written).toEqual([{ "text/html": toCarrier(BYTES, "Hello"), "text/plain": "Hello" }]);
  vi.useRealTimers();

  written = [];
  const nothing = engine({ picture: Promise.resolve(null) });
  await copySelection(nothing.client, nothing.ui);
  expect(written).toEqual([{ "text/html": toCarrier(BYTES, "Hello"), "text/plain": "Hello" }]);
});

test("t15 a missing or refusing clipboard keeps the copy inside the tab, with one message", async () => {
  rejectAll = true;
  const refused = engine();
  await copySelection(refused.client, refused.ui);
  expect(internalClipboard.get()).toEqual({ bytes: BYTES, text: "Hello" });
  expect(toasts()).toEqual([
    "Copied inside this tab only: the browser did not allow access to the clipboard.",
  ]);
  expect(refused.ui.getState().action).toMatchObject({ kind: "copied", count: 2 });

  for (const toast of toastQueue.visibleToasts) toastQueue.close(toast.key);
  internalClipboard.clear();
  removeClipboard();
  const missing = engine();
  await copySelection(missing.client, missing.ui);
  expect(missing.renderSelection).not.toHaveBeenCalled();
  expect(internalClipboard.get()).toEqual({ bytes: BYTES, text: "Hello" });
  expect(toasts()).toEqual([
    "Copied inside this tab only: the browser did not allow access to the clipboard.",
  ]);
});

test("t15 cut deletes the answered roots after the picture, and nothing when the query fails", async () => {
  const picture = deferred<Uint8Array | null>();
  const cut = engine({ picture: picture.promise });
  // The selection changes after the press: the engine's answer names what is deleted.
  cut.client.viewModels.selection.setState({
    revision: 2,
    state: { ...cut.client.viewModels.selection.getState().state, ids: ["z"] },
  });
  const done = copySelection(cut.client, cut.ui, true);
  await flush();
  expect(cut.dispatched).toEqual([]);
  picture.resolve(PICTURE);
  await done;
  expect(cut.dispatched).toEqual([{ type: "DeleteNodes", ids: ["a", "b"] }]);
  expect(cut.order.indexOf("dispatch DeleteNodes")).toBeGreaterThan(
    cut.order.indexOf("renderSelection"),
  );
  expect(cut.ui.getState().action).toMatchObject({ kind: "cut", count: 2 });

  const failing = engine({ fragment: Promise.reject(rejection("clipboard.too_large")) });
  await copySelection(failing.client, failing.ui, true);
  expect(failing.dispatched).toEqual([]);
  expect(internalClipboard.get()).toEqual({ bytes: BYTES, text: "Hello" });
  expect(failing.ui.getState().action).toBeNull();
  expect(toasts()).toEqual(["The selection is too large to copy."]);
});

test("t15 the announcements", async () => {
  const { actionMessage } = await import("../../editor/selection-announcer");
  const selection = createViewModelStores().selection.getState().state;
  const message = (kind: "copied" | "cut" | "pasted" | "pastedText", count: number) =>
    actionMessage({ kind, count, serial: 1 }, selection);
  expect(message("copied", 2)).toBe("Copied 2 layers");
  expect(message("copied", 1)).toBe("Copied layer");
  expect(message("cut", 2)).toBe("Cut 2 layers");
  expect(message("pasted", 2)).toBe("Pasted 2 layers");
  expect(message("pasted", 1)).toBe("Pasted layer");
  expect(message("pastedText", 1)).toBe("Pasted text");
});

// T-16: paste.

function pasteEvent(data: Record<string, string>, files: File[] = []): Event {
  const event = new Event("paste", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "clipboardData", {
    value: { getData: (type: string) => data[type] ?? "", files, types: Object.keys(data) },
  });
  return event;
}

const carrier = toCarrier(BYTES, "Hello");
const png = new File([PICTURE], "image.png", { type: "image/png" });

test("t16 a paste event pastes the fragment first, with Auto", async () => {
  const { client, ui, dispatched } = engine();
  const stop = connectClipboard(client, ui);
  const event = pasteEvent({ "text/html": carrier, "text/plain": "Hello" }, [png]);
  document.body.dispatchEvent(event);
  await flush();
  expect(event.defaultPrevented).toBe(true);
  expect(dispatched).toEqual([
    { type: "Paste", content: { type: "Fragment", bytes: BYTES }, placement: { type: "Auto" } },
  ]);
  expect(ui.getState().action).toMatchObject({ kind: "pasted", count: 2 });
  stop();
});

test("t16 image files come before text, and are placed as SPEC-EDT-004 places them", async () => {
  const { client, ui, dispatched } = engine();
  await pasteContents(
    client,
    ui,
    { html: "<b>x</b>", text: "Hello", images: [png] },
    {
      type: "Auto",
    },
  );
  expect(dispatched).toMatchObject([{ type: "ImportImage", name: "image.png" }]);
});

test("t16 text is pasted as text, and announced", async () => {
  const { client, ui, dispatched } = engine();
  await pasteContents(client, ui, { html: "", text: "Hi there", images: [] }, { type: "Auto" });
  expect(dispatched).toEqual([
    { type: "Paste", content: { type: "Text", text: "Hi there" }, placement: { type: "Auto" } },
  ]);
  expect(ui.getState().action).toMatchObject({ kind: "pastedText" });
});

test("t16 a fragment that cannot be pasted falls through to the next representation", async () => {
  for (const code of ["clipboard.assets_missing", "clipboard.unreadable", "clipboard.too_new"]) {
    const images = engine({ pasteErrors: [rejection(code, { count: 1 })] });
    await pasteContents(
      images.client,
      images.ui,
      { html: carrier, text: "", images: [png] },
      {
        type: "Auto",
      },
    );
    expect(images.dispatched.map((command) => command.type)).toEqual(["Paste", "ImportImage"]);

    const text = engine({ pasteErrors: [rejection(code, { count: 1 })] });
    await pasteContents(
      text.client,
      text.ui,
      { html: carrier, text: "Hello", images: [] },
      {
        type: "Auto",
      },
    );
    expect(text.dispatched.at(-1)).toMatchObject({ content: { type: "Text", text: "Hello" } });
  }
  expect(toasts()).toEqual([]);
});

test("t16 the failure is reported only when nothing follows; other errors stop", async () => {
  internalClipboard.set({ bytes: new Uint8Array([9]), text: "held" });
  const last = engine({ pasteErrors: [rejection("clipboard.too_new")] });
  await pasteContents(
    last.client,
    last.ui,
    { html: carrier, text: "", images: [] },
    {
      type: "Auto",
    },
  );
  expect(last.dispatched).toHaveLength(1);
  expect(toasts()).toEqual(["The copied content comes from a newer version of Chromavel."]);

  for (const toast of toastQueue.visibleToasts) toastQueue.close(toast.key);
  const other = engine({ pasteErrors: [rejection("op.invalid_value")] });
  await pasteContents(
    other.client,
    other.ui,
    { html: carrier, text: "Hello", images: [] },
    {
      type: "Auto",
    },
  );
  expect(other.dispatched).toHaveLength(1);
  expect(toasts()).toHaveLength(1);

  // A carrier whose value cannot be decoded is reported as unreadable, and changes nothing.
  for (const toast of toastQueue.visibleToasts) toastQueue.close(toast.key);
  const damaged = engine();
  const html = '<span data-chromavel-fragment="a+b">x</span>';
  await pasteContents(
    damaged.client,
    damaged.ui,
    { html, text: "", images: [] },
    {
      type: "Auto",
    },
  );
  expect(damaged.dispatched).toEqual([]);
  expect(toasts()).toEqual(["The copied content could not be read."]);
});

test("t16 nothing usable pastes the internal clipboard, else says there is nothing", async () => {
  const empty = engine();
  await pasteContents(
    empty.client,
    empty.ui,
    { html: "<p></p>", text: "", images: [] },
    {
      type: "Auto",
    },
  );
  expect(empty.dispatched).toEqual([]);
  expect(toasts()).toEqual(["Nothing to paste."]);

  internalClipboard.set({ bytes: new Uint8Array([9]), text: "held" });
  const held = engine();
  await pasteContents(
    held.client,
    held.ui,
    { html: "", text: "", images: [] },
    {
      type: "InPlace",
    },
  );
  expect(held.dispatched).toEqual([
    {
      type: "Paste",
      content: { type: "Fragment", bytes: new Uint8Array([9]) },
      placement: { type: "InPlace" },
    },
  ]);
});

test("t16 the paste event is left to text fields, dialogs and menus", async () => {
  const { client, ui, dispatched } = engine();
  const stop = connectClipboard(client, ui);
  const input = document.createElement("input");
  const dialog = document.createElement("div");
  dialog.setAttribute("aria-modal", "true");
  document.body.append(input);
  const event = pasteEvent({ "text/plain": "Hello" });
  input.dispatchEvent(event);
  document.body.append(dialog);
  const inDialog = pasteEvent({ "text/plain": "Hello" });
  document.body.dispatchEvent(inDialog);
  dialog.remove();
  const menu = document.createElement("div");
  menu.setAttribute("role", "menu");
  const entry = document.createElement("button");
  menu.append(entry);
  document.body.append(menu);
  entry.focus();
  const inMenu = pasteEvent({ "text/plain": "Hello" });
  entry.dispatchEvent(inMenu);
  await flush();
  expect([event, inDialog, inMenu].map((e) => e.defaultPrevented)).toEqual([false, false, false]);
  expect(dispatched).toEqual([]);
  stop();
});

test("t16 a paste event in a read-only document is left alone", async () => {
  const { client, ui, dispatched } = engine({ readOnly: true });
  const stop = connectClipboard(client, ui);
  const event = pasteEvent({ "text/plain": "Hello" });
  document.body.dispatchEvent(event);
  await flush();
  expect(event.defaultPrevented).toBe(false);
  expect(dispatched).toEqual([]);
  stop();
});

test("t16 commands read the clipboard and paste with their placement", async () => {
  clipboardItems = [item({ "text/html": carrier, "text/plain": "Hello" })];
  for (const placement of [
    { type: "Auto" },
    { type: "InPlace" },
    { type: "At", canvas: [10, 20] },
  ] satisfies PastePlacement[]) {
    const { client, ui, dispatched } = engine();
    await pasteFromCommand(client, ui, placement, false);
    expect(dispatched).toEqual([
      { type: "Paste", content: { type: "Fragment", bytes: BYTES }, placement },
    ]);
  }
  clipboardItems = [item({ "image/png": new Blob([PICTURE], { type: "image/png" }) })];
  const images = engine();
  images.client.viewModels.viewport.setState({
    revision: 2,
    state: { ...images.client.viewModels.viewport.getState().state, canvasSize: [800, 600] },
  });
  await pasteFromCommand(images.client, images.ui, { type: "At", canvas: [10, 20] }, false);
  expect(images.dispatched).toMatchObject([{ type: "ImportImage", canvas: [10, 20] }]);
  await pasteFromCommand(images.client, images.ui, { type: "Auto" }, false);
  expect(images.dispatched.at(-1)).toMatchObject({ type: "ImportImage", canvas: [400, 300] });
});

test("t16 a refused or missing read pastes the internal clipboard, else asks for the shortcut", async () => {
  readRefused = true;
  const none = engine();
  await pasteFromCommand(none.client, none.ui, { type: "Auto" }, false);
  expect(none.dispatched).toEqual([]);
  expect(toasts()).toEqual(["Press Ctrl+V to paste."]);
  for (const toast of toastQueue.visibleToasts) toastQueue.close(toast.key);
  await pasteFromCommand(none.client, none.ui, { type: "Auto" }, true);
  expect(toasts()).toEqual(["Press ⌘V to paste."]);

  internalClipboard.set({ bytes: BYTES, text: "Hello" });
  removeClipboard();
  const held = engine();
  await pasteFromCommand(held.client, held.ui, { type: "InPlace" }, false);
  expect(held.dispatched).toEqual([
    { type: "Paste", content: { type: "Fragment", bytes: BYTES }, placement: { type: "InPlace" } },
  ]);
});

test("t16 the notice of images left out is a message", () => {
  const { client, ui, notices } = engine();
  const stop = connectClipboard(client, ui);
  for (const notice of notices) {
    notice({
      notice: { code: "clipboard.assets_missing", severity: "warning", params: { count: 2 } },
    });
  }
  expect(toasts()).toEqual(["2 images were not pasted: their files are not in this browser."]);
  stop();
});

test("t16 while a text is edited, cut, copy and paste act on the text (FR-30)", async () => {
  const { client, ui, inputs, dispatched, editText, query } = engine();
  editText({ content: "Hello world", anchor: 6, focus: 11 });
  await copySelection(client, ui);
  expect(written).toEqual([{ "text/plain": "world" }]);
  expect(inputs).toEqual([]);
  await copySelection(client, ui, true);
  expect(written.at(-1)).toEqual({ "text/plain": "world" });
  expect(inputs).toEqual([{ type: "TextDelete", unit: "grapheme", forward: false }]);
  expect(query).not.toHaveBeenCalled();

  clipboardItems = [item({ "text/plain": "pasted" })];
  await pasteFromCommand(client, ui, { type: "Auto" }, false);
  expect(inputs.at(-1)).toEqual({ type: "TextInput", text: "pasted" });
  expect(dispatched).toEqual([]);

  readRefused = true;
  await pasteFromCommand(client, ui, { type: "Auto" }, false);
  expect(toasts()).toEqual(["Press Ctrl+V to paste."]);
});
