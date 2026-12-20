// Delivering an export (SPEC-EXP-001 FR-11, FR-12, FR-30 – FR-32): the save picker opens
// first, within the user's action, where the browser has one; the export then runs with
// its progress in the ui store, and its file is written through the picker's handle or
// handed over as a download. A dismissed picker starts nothing. A cancellation or a
// failure writes nothing and removes the file the picker created, which is the one still
// empty: a file that was there before keeps its content. A failed write offers the
// download instead.

import type {
  EngineClient,
  EngineError,
  Exported,
  ExporterInfo,
  ExportRequest,
} from "@chromavel/engine-client";
import { TOAST_TIMEOUT_MS, toastQueue } from "@chromavel/ui";
import type { StoreApi } from "zustand/vanilla";

import { exportFileName } from "../../editor/file-name";
import { downloadBytes } from "../../editor/ProjectScreens";
import { errorMessage, messageOr, t } from "../../i18n/messages";
import type { PreferencesState } from "../../stores/preferences";
import type { UiState } from "../../stores/ui";
import type { ExportSettings } from "./settings";

/** The writable of the File System Access API, as far as it is used here. */
interface WritableLike {
  write(data: Blob): Promise<void>;
  close(): Promise<void>;
}

export interface ExportFileHandle {
  readonly name: string;
  createWritable(): Promise<WritableLike>;
  getFile?(): Promise<{ size: number }>;
  remove?(): Promise<void>;
}

export interface ExportPickers {
  showSaveFilePicker?: (options: {
    suggestedName: string;
    types: { description: string; accept: Record<string, string[]> }[];
  }) => Promise<ExportFileHandle>;
}

/** The page's save picker; none in browsers without the File System Access API. */
export function exportPickers(): ExportPickers {
  return typeof window === "undefined" ? {} : (window as unknown as ExportPickers);
}

/** What was delivered last, for the test hook `exports.last()` (section 7). */
export interface Delivery {
  name: string;
  bytes: Uint8Array;
  mediaType: string;
  /** Counts the deliveries of this page, so that a test tells one from the next. */
  serial: number;
}

let lastDelivery: Delivery | null = null;
/** Counts abandoned exports: an outcome that arrives after its export was abandoned is dropped. */
let generation = 0;

export function lastExport(): Delivery | null {
  return lastDelivery;
}

/**
 * Leaving the editor (section 9): a running export is cancelled, the dialog closed and
 * whatever the export still answers is ignored.
 */
export function abandonExport(ui: StoreApi<UiState>): void {
  generation += 1;
  const { exporting } = ui.getState();
  if (exporting.phase === "running") exporting.cancel();
  ui.getState().setExporting({ phase: "settings" });
  ui.getState().setExportOpen(false);
}

export interface ExportDeps {
  client: Pick<EngineClient, "export">;
  ui: StoreApi<UiState>;
  preferences: StoreApi<PreferencesState>;
  pickers: ExportPickers;
  download?: (bytes: Uint8Array, name: string, type: string) => void;
}

export interface ExportJob {
  request: ExportRequest;
  exporter: ExporterInfo;
  /** The design's name, for the suggested file name (FR-11). */
  designName: string;
  settings: ExportSettings;
}

/** The localized name of an exporter (TR-13). */
export function formatName(exporter: Pick<ExporterInfo, "id" | "extension">): string {
  return messageOr(`export.format.${exporter.id}`, exporter.extension.toUpperCase());
}

function engineError(reason: unknown): EngineError {
  if (typeof reason === "object" && reason !== null && "error" in reason) {
    const error = reason.error;
    if (typeof error === "object" && error !== null && "code" in error) {
      return error as EngineError;
    }
  }
  return { code: "export.encode_failed", severity: "error" };
}

function cancelled(error: unknown): boolean {
  return error instanceof DOMException && error.name === "AbortError";
}

/** Removes the file the picker created for an export that delivered nothing. */
async function discard(handle: ExportFileHandle | null): Promise<void> {
  if (handle?.getFile === undefined || handle.remove === undefined) return;
  try {
    if ((await handle.getFile()).size === 0) await handle.remove();
  } catch {
    // The file is gone or out of reach: nothing is left to remove.
  }
}

async function write(handle: ExportFileHandle, file: Exported): Promise<void> {
  const writable = await handle.createWritable();
  await writable.write(new Blob([file.bytes as Uint8Array<ArrayBuffer>], { type: file.mediaType }));
  await writable.close();
}

function announceDone(name: string, warnings: readonly EngineError[]): void {
  toastQueue.add({ title: t("export.done", { file: name }) }, { timeout: TOAST_TIMEOUT_MS });
  if (warnings.length > 0) {
    toastQueue.add(
      { title: warnings.map((warning) => errorMessage(warning)).join(" ") },
      { timeout: TOAST_TIMEOUT_MS },
    );
  }
}

/**
 * "Export" in the dialog (FR-12, FR-30, FR-31): resolves when the export has ended and its
 * outcome is in the ui store, the toasts shown and the file delivered.
 */
export async function runExport(deps: ExportDeps, job: ExportJob): Promise<void> {
  const { client, ui, preferences, pickers, download = downloadBytes } = deps;
  const { request, exporter } = job;
  const name = exportFileName(
    job.designName,
    request.scale,
    exporter.extension,
    t("editor.untitled"),
  );
  let handle: ExportFileHandle | null = null;
  if (pickers.showSaveFilePicker !== undefined) {
    try {
      handle = await pickers.showSaveFilePicker({
        suggestedName: name,
        types: [
          {
            description: formatName(exporter),
            accept: { [exporter.mediaType]: [`.${exporter.extension}`] },
          },
        ],
      });
    } catch (error) {
      // A dismissed picker starts nothing (section 8); outside a user's action it refuses,
      // and the download still works.
      if (cancelled(error)) return;
    }
  }
  const mine = generation;
  preferences.getState().setExport({
    format: request.format,
    scale: request.scale,
    options: job.settings.options,
  });
  const state = ui.getState();
  const running = client.export(request, ({ fraction, stage }) => {
    const current = ui.getState().exporting;
    if (current.phase === "running") ui.getState().setExporting({ ...current, fraction, stage });
  });
  state.setExporting({
    phase: "running",
    fraction: 0,
    stage: "prepare",
    cancel: () => {
      running.cancel();
    },
  });
  let file: Exported;
  try {
    file = await running.result;
  } catch (reason) {
    const error = engineError(reason);
    await discard(handle);
    if (mine !== generation) return;
    if (error.code === "export.cancelled") {
      ui.getState().setExporting({ phase: "settings", cancelled: true });
      return;
    }
    ui.getState().setExporting({ phase: "failed", message: errorMessage(error), download: null });
    ui.getState().setExportOpen(true);
    return;
  }
  if (mine !== generation) return;
  let delivered = name;
  if (handle === null) {
    download(file.bytes, name, file.mediaType);
  } else {
    try {
      await write(handle, file);
      delivered = handle.name;
    } catch {
      if (mine !== generation) return;
      const bytes = file.bytes;
      ui.getState().setExporting({
        phase: "failed",
        message: errorMessage({ code: "file.write_failed", severity: "error" }),
        download: () => {
          download(bytes, name, file.mediaType);
          lastDelivery = {
            name,
            bytes,
            mediaType: file.mediaType,
            serial: (lastDelivery?.serial ?? 0) + 1,
          };
          ui.getState().setExporting({ phase: "settings" });
          ui.getState().setExportOpen(false);
          announceDone(name, file.warnings);
        },
      });
      ui.getState().setExportOpen(true);
      return;
    }
  }
  lastDelivery = {
    name: delivered,
    bytes: file.bytes,
    mediaType: file.mediaType,
    serial: (lastDelivery?.serial ?? 0) + 1,
  };
  ui.getState().setExporting({ phase: "settings" });
  ui.getState().setExportOpen(false);
  announceDone(delivered, file.warnings);
}
