// Copy, cut and paste in the editor (SPEC-EDT-008 FR-21 – FR-31). Copy asks the engine for
// the selection's fragment and writes it to the system clipboard with its plain text and,
// when it can, its picture; the internal clipboard keeps it in any case. Paste takes the
// first usable representation of what the browser's `paste` event carries, or of what the
// Clipboard API reads for a menu command, and sends it to the engine. While a text is
// edited, the menu's commands act on the text instead (FR-30).

import {
  type EngineClient,
  EngineRequestError,
  type PastePlacement,
  type TextInputState,
} from "@chromavel/engine-client";
import { TOAST_TIMEOUT_MS, toastQueue } from "@chromavel/ui";
import type { StoreApi } from "zustand/vanilla";

import { formatShortcut, isTextField, shortcutsSuspended } from "../../commands/shortcuts";
import { canPlace, placeImages } from "../../editor/place-images";
import { selected } from "../../editor/text-proxy";
import { errorMessage, t } from "../../i18n/messages";
import type { UiState } from "../../stores/ui";
import { ATTRIBUTE, fromCarrier, toCarrier } from "./carrier";
import {
  canWrite,
  canWritePng,
  type ClipboardContents,
  eventContents,
  internalClipboard,
  readContents,
  readText,
  writeItems,
  writeText,
} from "./system-clipboard";

/** The picture's longest side, pixels (FR-24). */
export const PICTURE_MAX_SIDE = 4096;
/** How long the picture may take before the write goes without it, ms (FR-24). */
export const PICTURE_TIMEOUT_MS = 1000;

/** The failures of a pasted fragment after which the next representation is tried (FR-27). */
const FALL_THROUGH = new Set([
  "clipboard.assets_missing",
  "clipboard.unreadable",
  "clipboard.too_new",
]);

function toast(title: string) {
  toastQueue.add({ title }, { timeout: TOAST_TIMEOUT_MS });
}

/** Shows a rejected command's error; anything else (a failed engine) is reported elsewhere. */
function report(reason: unknown) {
  if (reason instanceof EngineRequestError) toast(errorMessage(reason.error));
}

/** The text being edited, if any (FR-30). */
function editedText(client: EngineClient): TextInputState | undefined {
  return client.viewModels.tool.getState().state.textInput;
}

/** `promise`'s value, or `null` once `ms` have passed. */
function within<T>(promise: Promise<T | null>, ms: number): Promise<T | null> {
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      resolve(null);
    }, ms);
    void promise.then(
      (value) => {
        clearTimeout(timer);
        resolve(value);
      },
      () => {
        clearTimeout(timer);
        resolve(null);
      },
    );
  });
}

/** FR-30: copies the edited text's selection as plain text; a cut also deletes it. */
function copyText(client: EngineClient, state: TextInputState, cut: boolean): Promise<void> {
  const text = selected(state);
  if (text === "") return Promise.resolve();
  const written = writeText(text).catch(() => undefined);
  if (cut) client.sendInput({ type: "TextDelete", unit: "grapheme", forward: false });
  return written;
}

/**
 * "Copy" (FR-22, FR-24, FR-25) or, with `cut`, "Cut" (FR-23). Call it in the user's action:
 * the write starts before the engine answers, with values that resolve when it has.
 * Resolves when everything is done; never rejects.
 */
export function copySelection(
  client: EngineClient,
  ui: StoreApi<UiState>,
  cut = false,
): Promise<void> {
  const text = editedText(client);
  if (text !== undefined) return copyText(client, text, cut);

  const fragment = client.query({ type: "SerializeSelection" }).then((result) => {
    if (result.type !== "Fragment") throw new Error(`unexpected ${result.type}`);
    return result;
  });
  const withPicture = canWritePng();
  const picture = withPicture
    ? within(client.renderSelection(PICTURE_MAX_SIDE), PICTURE_TIMEOUT_MS)
    : Promise.resolve(null);
  const items = (png: boolean): Record<string, Promise<Blob>> => ({
    "text/html": fragment.then(
      ({ bytes, text }) => new Blob([toCarrier(bytes, text)], { type: "text/html" }),
    ),
    "text/plain": fragment.then(({ text }) => new Blob([text], { type: "text/plain" })),
    ...(png
      ? {
          "image/png": picture.then((bytes) => {
            if (bytes === null) throw new Error("no picture");
            return new Blob([bytes as Uint8Array<ArrayBuffer>], { type: "image/png" });
          }),
        }
      : {}),
  });
  const write = writeItems(items(withPicture)).then(
    () => true,
    () => false,
  );

  return (async () => {
    let answer;
    try {
      answer = await fragment;
    } catch (reason) {
      report(reason);
      return;
    }
    internalClipboard.set({ bytes: answer.bytes, text: answer.text });
    let written = await write;
    if (!written && withPicture && canWrite()) {
      written = await writeItems(items(false)).then(
        () => true,
        () => false,
      );
    }
    if (!written) toast(t("clipboard.tabOnly"));
    const count = answer.ids.length;
    if (!cut) {
      ui.getState().announce("copied", { count });
      return;
    }
    await picture;
    try {
      await client.dispatch({ type: "DeleteNodes", ids: answer.ids });
      ui.getState().announce("cut", { count });
    } catch (reason) {
      report(reason);
    }
  })();
}

/** Pastes a fragment; resolves with the rejection, or `null` once pasted and announced. */
async function pasteFragment(
  client: EngineClient,
  ui: StoreApi<UiState>,
  bytes: Uint8Array,
  placement: PastePlacement,
): Promise<EngineRequestError | null> {
  try {
    const outcome = await client.dispatch({
      type: "Paste",
      content: { type: "Fragment", bytes },
      placement,
    });
    ui.getState().announce("pasted", { count: outcome.created.length });
    return null;
  } catch (reason) {
    if (reason instanceof EngineRequestError) return reason;
    return null;
  }
}

/** The internal clipboard's fragment pasted (FR-27, FR-28); whether there was one. */
async function pasteHeld(
  client: EngineClient,
  ui: StoreApi<UiState>,
  placement: PastePlacement,
): Promise<boolean> {
  const fragment = internalClipboard.get();
  if (fragment === null) return false;
  report(await pasteFragment(client, ui, fragment.bytes, placement));
  return true;
}

/**
 * Pastes the first usable representation of `contents` (FR-27): a fragment, then image
 * files, then plain text, falling through a fragment that cannot be pasted; then the
 * internal clipboard; otherwise says that there is nothing to paste.
 */
export async function pasteContents(
  client: EngineClient,
  ui: StoreApi<UiState>,
  contents: ClipboardContents,
  placement: PastePlacement,
): Promise<void> {
  let failure: string | null = null;
  const bytes = fromCarrier(contents.html);
  if (bytes !== null) {
    const error = await pasteFragment(client, ui, bytes, placement);
    if (error === null) return;
    if (!FALL_THROUGH.has(error.error.code)) {
      report(error);
      return;
    }
    failure = errorMessage(error.error);
  } else if (contents.html.includes(ATTRIBUTE)) {
    // A carrier whose value cannot be decoded: the engine would not read it either.
    failure = t("error.clipboard.unreadable");
  }
  if (contents.images.length > 0) {
    const at = placement.type === "At" ? placement.canvas : undefined;
    await placeImages(client, ui, contents.images, at);
    return;
  }
  if (contents.text !== "") {
    try {
      await client.dispatch({
        type: "Paste",
        content: { type: "Text", text: contents.text },
        placement,
      });
      ui.getState().announce("pastedText");
    } catch (reason) {
      report(reason);
    }
    return;
  }
  if (failure !== null) {
    toast(failure);
    return;
  }
  if (!(await pasteHeld(client, ui, placement))) toast(t("clipboard.nothing"));
}

/** The message that asks for the platform's paste shortcut (FR-28). */
export function pressToPaste(apple: boolean): string {
  return t("clipboard.pressToPaste", { shortcut: formatShortcut({ key: "v", mod: true }, apple) });
}

/**
 * "Paste", "Paste in place" and "Paste here" from a menu (FR-28 – FR-30): reads the system
 * clipboard in the user's action, then pastes as FR-27 says. A missing or refused read
 * pastes the internal clipboard, or asks for the shortcut. While a text is edited, inserts
 * the clipboard's plain text.
 */
export async function pasteFromCommand(
  client: EngineClient,
  ui: StoreApi<UiState>,
  placement: PastePlacement,
  apple: boolean,
): Promise<void> {
  if (editedText(client) !== undefined) {
    try {
      const text = await readText();
      if (text !== "") client.sendInput({ type: "TextInput", text });
    } catch {
      toast(pressToPaste(apple));
    }
    return;
  }
  let contents: ClipboardContents;
  try {
    contents = await readContents();
  } catch {
    if (!(await pasteHeld(client, ui, placement))) toast(pressToPaste(apple));
    return;
  }
  await pasteContents(client, ui, contents, placement);
}

/**
 * Pastes what the browser's `paste` event carries when focus is in the editor outside text
 * fields, dialogs and menus (FR-26), and shows the notice of images left out of a paste
 * (FR-29). Returns a function that stops both.
 */
export function connectClipboard(client: EngineClient, ui: StoreApi<UiState>): () => void {
  const onPaste = (event: ClipboardEvent) => {
    if (event.defaultPrevented || isTextField(event.target) || shortcutsSuspended(document)) {
      return;
    }
    if (!canPlace(client)) return;
    event.preventDefault();
    void pasteContents(client, ui, eventContents(event.clipboardData), { type: "Auto" });
  };
  const stopNotices = client.on("Notice", ({ notice }) => {
    if (notice.code !== "clipboard.assets_missing") return;
    toast(t("clipboard.imagesLeftOut", { count: Number(notice.params?.count ?? 0) }));
  });
  document.addEventListener("paste", onPaste);
  return () => {
    stopNotices();
    document.removeEventListener("paste", onPaste);
  };
}
