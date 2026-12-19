// The system clipboard, through the browser's asynchronous Clipboard API, and the internal
// clipboard (SPEC-EDT-008 FR-22, FR-24, FR-25, FR-28). Every function here is called only in
// response to a user action (FR-31, TR-8). What is read is handed on as it is: the carrier
// is found by `carrier.ts`, and everything else is the engine's to check.

import { pastedImages } from "../../editor/place-images";

/** What the clipboard holds, in the representations the editor uses (FR-27). */
export interface ClipboardContents {
  /** `text/html`; empty when absent. */
  html: string;
  /** `text/plain`; empty when absent. */
  text: string;
  /** Image files, in the clipboard's order. */
  images: File[];
}

/** The fragment of the last copy or cut, with its plain text (FR-25). */
export interface HeldFragment {
  bytes: Uint8Array;
  text: string;
}

let held: HeldFragment | null = null;

/** The internal clipboard: the last fragment this tab copied, in the page's memory (FR-25). */
export const internalClipboard = {
  get: (): HeldFragment | null => held,
  set: (fragment: HeldFragment): void => {
    held = fragment;
  },
  clear: (): void => {
    held = null;
  },
};

type ItemConstructor = typeof ClipboardItem & { supports?: (type: string) => boolean };

function itemConstructor(): ItemConstructor | undefined {
  return (globalThis as { ClipboardItem?: ItemConstructor }).ClipboardItem;
}

function clipboard(): Partial<Clipboard> | undefined {
  return (globalThis.navigator as Partial<Navigator> | undefined)?.clipboard;
}

/** Whether the browser can write several representations at once: an insecure context or
 * an older browser cannot (FR-25). */
export function canWrite(): boolean {
  return typeof clipboard()?.write === "function" && itemConstructor() !== undefined;
}

/** Whether a write may include `image/png`: `ClipboardItem.supports`, or, where that is
 * missing, `ClipboardItem` itself (FR-24). */
export function canWritePng(): boolean {
  const Item = itemConstructor();
  if (Item === undefined || !canWrite()) return false;
  return typeof Item.supports === "function" ? Item.supports("image/png") : true;
}

/**
 * Writes one item whose representations resolve later, so that the write can start in the
 * user's action before the engine has answered (FR-22). Rejects when the API is missing,
 * when the browser or the user refuses, and when a value rejects.
 */
export async function writeItems(items: Record<string, Promise<Blob>>): Promise<void> {
  const Item = itemConstructor();
  const write = clipboard()?.write;
  if (Item === undefined || write === undefined) throw new Error("clipboard.write is missing");
  await write.call(navigator.clipboard, [new Item(items)]);
}

/** Writes `text` as `text/plain` (FR-30). */
export async function writeText(text: string): Promise<void> {
  const write = clipboard()?.writeText;
  if (write === undefined) throw new Error("clipboard.writeText is missing");
  await write.call(navigator.clipboard, text);
}

/** Reads `text/plain` (FR-30); rejects when the API is missing or the read is refused. */
export async function readText(): Promise<string> {
  const read = clipboard()?.readText;
  if (read === undefined) throw new Error("clipboard.readText is missing");
  return read.call(navigator.clipboard);
}

/** The file name of an image read from the clipboard, as browsers name pasted images. */
function imageName(type: string): string {
  return `image.${type.slice("image/".length)}`;
}

/**
 * Reads the clipboard for a paste without a `paste` event (FR-28); rejects when the API is
 * missing or the read is refused. A representation that cannot be read is left out.
 */
export async function readContents(): Promise<ClipboardContents> {
  const read = clipboard()?.read;
  if (read === undefined) throw new Error("clipboard.read is missing");
  const items = await read.call(navigator.clipboard);
  const contents: ClipboardContents = { html: "", text: "", images: [] };
  for (const item of items) {
    for (const type of item.types) {
      const blob = await item.getType(type).catch(() => null);
      if (blob === null) continue;
      if (type === "text/html" && contents.html === "") contents.html = await blob.text();
      else if (type === "text/plain" && contents.text === "") contents.text = await blob.text();
      else if (type.startsWith("image/")) {
        contents.images.push(new File([blob], imageName(type), { type }));
      }
    }
  }
  return contents;
}

/** What a `paste` event carries (FR-26); its files that are images, as SPEC-EDT-004 FR-22
 * places them. */
export function eventContents(data: DataTransfer | null): ClipboardContents {
  if (data === null) return { html: "", text: "", images: [] };
  return {
    html: data.getData("text/html"),
    text: data.getData("text/plain"),
    images: pastedImages(data),
  };
}
