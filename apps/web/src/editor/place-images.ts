// Placing images (SPEC-EDT-004 FR-20 – FR-25, section 8): the picker, drop and paste each
// send one `ImportImage` per file, in order, centered at a canvas point with a cascade of
// 24 CSS px; the engine chooses the target and fits the image. A file that fails gets a
// toast naming it and the reason; while placing, the editor's busy count is raised so that
// the status bar can say so after 300 ms.

import { type EngineClient, type EngineError, EngineRequestError } from "@chromavel/engine-client";
import { TOAST_TIMEOUT_MS, toastQueue } from "@chromavel/ui";
import type { StoreApi } from "zustand/vanilla";

import { type MessageId, t } from "../i18n/messages";
import type { UiState } from "../stores/ui";

/** The offset between cascaded images, CSS px (FR-21). */
export const CASCADE_OFFSET = 24;
/** How long an import runs before the status bar says so, ms (FR-25). */
export const BUSY_DELAY_MS = 300;
/** The picker's file types: the formats of SPEC-AST-001 FR-4. */
export const IMAGE_TYPES = "image/png,image/jpeg,image/webp,image/gif";

/** The center of the `index`th of several files placed at `point` (FR-21). */
export function cascade(point: [number, number], index: number): [number, number] {
  return [point[0] + CASCADE_OFFSET * index, point[1] + CASCADE_OFFSET * index];
}

/** Whether a drag carries files, so that the canvas accepts it (FR-21). */
export function carriesFiles(data: DataTransfer | null): boolean {
  return data !== null && Array.from(data.types).includes("Files");
}

/** The files dropped: all of them; the engine reports those that are not images (FR-21). */
export function droppedFiles(data: DataTransfer | null): File[] {
  return data === null ? [] : Array.from(data.files);
}

/** The image files pasted; anything else is ignored until SPEC-EDT-008 (FR-22). */
export function pastedImages(data: DataTransfer | null): File[] {
  return droppedFiles(data).filter((file) => file.type.startsWith("image/"));
}

const FAILURES: Partial<Record<string, MessageId>> = {
  "asset.unsupported_format": "place.failed.unsupported",
  "asset.too_large": "place.failed.tooLarge",
  "asset.decode_failed": "place.failed.damaged",
  "asset.storage_failed": "place.failed.storage",
};

/** The message for a file that could not be placed (FR-24). */
export function failureMessage(code: string, name: string): string {
  return t(FAILURES[code] ?? "place.failed.other", { name });
}

/** The message for an image placed from a downscaled working copy (FR-24). */
export function downscaledMessage(notice: EngineError): string {
  const param = (key: string) => Number(notice.params?.[key] ?? 0);
  return t("place.downscaled", {
    width: param("width"),
    height: param("height"),
    workingWidth: param("workingWidth"),
    workingHeight: param("workingHeight"),
  });
}

function toast(title: string) {
  toastQueue.add({ title }, { timeout: TOAST_TIMEOUT_MS });
}

/** Whether placing images is possible: a ready engine with an editable document. */
export function canPlace(client: EngineClient | null): client is EngineClient {
  if (client?.status !== "ready") return false;
  const info = client.viewModels.documentInfo.getState().state;
  return info !== null && !info.readOnly;
}

/**
 * Places `files` centered at the canvas point `at`, cascaded; without `at`, at the center
 * of the canvas. Resolves when every file is placed or has failed.
 */
export async function placeImages(
  client: EngineClient,
  ui: StoreApi<UiState>,
  files: File[],
  at?: [number, number],
): Promise<void> {
  if (files.length === 0 || !canPlace(client)) return;
  const [width, height] = client.viewModels.viewport.getState().state.canvasSize;
  const point: [number, number] | undefined =
    at ?? (width > 0 && height > 0 ? [width / 2, height / 2] : undefined);
  ui.getState().beginPlacing();
  try {
    // Read every file first, then dispatch in order, so that the engine places them in order.
    const contents = await Promise.allSettled(
      files.map(async (file) => new Uint8Array(await file.arrayBuffer())),
    );
    const placed = contents.map((content, index) => {
      const name = files[index]?.name ?? "";
      if (content.status === "rejected") return Promise.reject(new Error(name));
      return client.dispatch({
        type: "ImportImage",
        bytes: content.value,
        name,
        ...(point === undefined ? {} : { canvas: cascade(point, index) }),
      });
    });
    const results = await Promise.allSettled(placed);
    results.forEach((result, index) => {
      if (result.status === "fulfilled") return;
      const reason: unknown = result.reason;
      const code = reason instanceof EngineRequestError ? reason.error.code : "";
      toast(failureMessage(code, files[index]?.name ?? ""));
    });
  } finally {
    ui.getState().endPlacing();
  }
}

/** Shows a toast for each downscaled image the engine reports (FR-24). */
export function connectPlacementNotices(client: EngineClient): () => void {
  return client.on("Notice", ({ notice }) => {
    if (notice.code === "asset.downscaled") toast(downscaledMessage(notice));
  });
}

/** Opens the browser's file picker and places the chosen files (FR-20). */
export function pickImages(client: EngineClient, ui: StoreApi<UiState>): void {
  const input = document.createElement("input");
  input.type = "file";
  input.accept = IMAGE_TYPES;
  input.multiple = true;
  input.addEventListener("change", () => {
    void placeImages(client, ui, Array.from(input.files ?? []));
  });
  input.click();
}

/** Whether `target` takes typed text, where paste belongs to the field (FR-22). */
function isTextField(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable || target instanceof HTMLTextAreaElement) return true;
  return target instanceof HTMLInputElement && target.type !== "file";
}

/**
 * Accepts file drags on `element` and places dropped files at the drop point, and places
 * images pasted anywhere in the document outside text fields (FR-21, FR-22).
 */
export function connectPlacement(
  element: HTMLElement,
  client: EngineClient,
  ui: StoreApi<UiState>,
): () => void {
  const onDragOver = (event: DragEvent) => {
    if (!carriesFiles(event.dataTransfer) || !canPlace(client)) return;
    event.preventDefault();
    if (event.dataTransfer !== null) event.dataTransfer.dropEffect = "copy";
  };
  const onDrop = (event: DragEvent) => {
    if (!carriesFiles(event.dataTransfer)) return;
    event.preventDefault();
    const bounds = element.getBoundingClientRect();
    void placeImages(client, ui, droppedFiles(event.dataTransfer), [
      event.clientX - bounds.left,
      event.clientY - bounds.top,
    ]);
  };
  const onPaste = (event: ClipboardEvent) => {
    if (isTextField(event.target)) return;
    const files = pastedImages(event.clipboardData);
    if (files.length === 0) return;
    event.preventDefault();
    void placeImages(client, ui, files);
  };
  element.addEventListener("dragover", onDragOver);
  element.addEventListener("drop", onDrop);
  document.addEventListener("paste", onPaste);
  return () => {
    element.removeEventListener("dragover", onDragOver);
    element.removeEventListener("drop", onDrop);
    document.removeEventListener("paste", onPaste);
  };
}
