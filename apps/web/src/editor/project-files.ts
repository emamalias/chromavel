// Project files (SPEC-EDT-009 FR-47 – FR-53, section 8): "Save to file…" writes the open
// design to a `.chromavel` file through the browser's save picker where it has one, then
// again to the same file for the rest of the editor session, and as a download elsewhere;
// "Open file…" imports the chosen files as new projects. Files that cannot be read are
// named in a toast with the reason.

import { ProjectRequestError, type ProjectsClient } from "@chromavel/engine-client";
import { TOAST_TIMEOUT_MS, toastQueue } from "@chromavel/ui";
import type { StoreApi } from "zustand/vanilla";

import { requestPersistence } from "../features/projects/home-actions";
import { errorMessage, t } from "../i18n/messages";
import type { UiState } from "../stores/ui";
import { projectFileName } from "./file-name";
import type { ProjectSession } from "./project-session";
import { downloadBytes } from "./ProjectScreens";

export const PROJECT_EXTENSION = ".chromavel";
const PROJECT_TYPE = "application/x-chromavel";
export const FILE_TYPES = [
  { description: "Chromavel design", accept: { [PROJECT_TYPE]: [PROJECT_EXTENSION] } },
];

/** The writable of the File System Access API, as far as it is used here. */
interface WritableLike {
  write(data: Blob): Promise<void>;
  close(): Promise<void>;
}

export interface SaveHandle {
  readonly name: string;
  createWritable(): Promise<WritableLike>;
}

interface OpenHandle {
  getFile(): Promise<File>;
}

/** The pickers of the File System Access API, where the browser has them (Chromium). */
export interface FilePickers {
  showSaveFilePicker?: (options: {
    suggestedName: string;
    types: typeof FILE_TYPES;
  }) => Promise<SaveHandle>;
  showOpenFilePicker?: (options: {
    multiple: boolean;
    types: typeof FILE_TYPES;
  }) => Promise<OpenHandle[]>;
}

/** The page's pickers; none in browsers without the File System Access API. */
export function browserPickers(): FilePickers {
  return typeof window === "undefined" ? {} : (window as unknown as FilePickers);
}

/** The handle chosen for a session's project (FR-48); not kept beyond the session. */
const kept = new WeakMap<object, SaveHandle>();

/** Whether `error` is the picker's answer to the user closing it. */
function cancelled(error: unknown): boolean {
  return error instanceof DOMException && error.name === "AbortError";
}

/** The code of a failed request, or `fallback`. */
function codeOf(error: unknown, fallback: string): string {
  return typeof error === "object" &&
    error !== null &&
    "code" in error &&
    typeof error.code === "string"
    ? error.code
    : fallback;
}

export interface SaveToFileDeps {
  session: Pick<ProjectSession, "copy">;
  /** The design's name, for the suggested file name (FR-49). */
  name: string;
  ui: StoreApi<UiState>;
  pickers: FilePickers;
}

/**
 * "Save to file…" (FR-47, FR-48): the picker opens first, within the user's action; the
 * file is then built from the document as the editor holds it and written. Resolves once
 * the toast with the result is shown; a closed picker does nothing.
 */
export async function saveToFile({ session, name, ui, pickers }: SaveToFileDeps): Promise<void> {
  const suggestedName = projectFileName(name, t("editor.untitled"));
  const pick = async (): Promise<SaveHandle | null | "cancelled"> => {
    if (pickers.showSaveFilePicker === undefined) return null;
    try {
      return await pickers.showSaveFilePicker({ suggestedName, types: FILE_TYPES });
    } catch (error) {
      // Outside a user's action the picker refuses; the download still works.
      return cancelled(error) ? "cancelled" : null;
    }
  };
  let handle = kept.get(session) ?? (await pick());
  if (handle === "cancelled") return;
  ui.getState().beginPreparingFile();
  try {
    const { file, missing } = await session.copy();
    const blob = new Blob([file as Uint8Array<ArrayBuffer>], { type: PROJECT_TYPE });
    let fileName = suggestedName;
    for (;;) {
      if (handle === null) {
        downloadBytes(file, suggestedName, PROJECT_TYPE);
        break;
      }
      try {
        const writable = await handle.createWritable();
        await writable.write(blob);
        await writable.close();
        kept.set(session, handle);
        fileName = handle.name;
        break;
      } catch (reason) {
        // A kept file that was moved or whose permission was withdrawn is forgotten, and
        // the picker asks again (section 9); a file just chosen is not asked for twice.
        const wasKept = kept.get(session) === handle;
        kept.delete(session);
        if (!wasKept) throw reason;
        handle = await pick();
        if (handle === "cancelled") return;
      }
    }
    toastQueue.add(
      {
        title: t("file.saved", { file: fileName }),
        ...(missing > 0 && { description: t("project.copy.missing", { count: missing }) }),
      },
      { timeout: TOAST_TIMEOUT_MS },
    );
  } catch (error) {
    toastQueue.add(
      { title: errorMessage({ code: codeOf(error, "file.write_failed"), severity: "error" }) },
      { timeout: TOAST_TIMEOUT_MS },
    );
  } finally {
    ui.getState().endPreparingFile();
  }
}

/** Lets the user choose project files: the open picker where it exists, else a file input. */
export async function chooseProjectFiles(pickers: FilePickers): Promise<File[]> {
  if (pickers.showOpenFilePicker !== undefined) {
    try {
      const handles = await pickers.showOpenFilePicker({ multiple: true, types: FILE_TYPES });
      return await Promise.all(handles.map((handle) => handle.getFile()));
    } catch (error) {
      if (cancelled(error)) return [];
      // Refused outside a user's action: the file input below.
    }
  }
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = PROJECT_EXTENSION;
    input.multiple = true;
    // A closed input leaves the promise pending: browsers may send `cancel` before the
    // `change` of a choice (Firefox under automation), so it is not an answer.
    input.addEventListener("change", () => {
      resolve(Array.from(input.files ?? []));
    });
    input.click();
  });
}

/** The reason a file could not be read, from its `format.*` or `project.*` code (FR-53). */
function importFailure(error: unknown): string {
  if (error instanceof ProjectRequestError) {
    return errorMessage({
      code: error.code,
      severity: "error",
      ...(error.params !== undefined && { params: error.params }),
    });
  }
  return errorMessage({ code: codeOf(error, "format.corrupt"), severity: "error" });
}

/**
 * Imports `files` as new projects (FR-52, FR-53) and resolves with the IDs imported: a
 * file that cannot be read gets a toast naming it and the reason, one with images it lacks
 * or that are damaged a toast with their count, and one from an older version says so.
 */
export async function importProjectFiles(
  projects: Pick<ProjectsClient, "import"> | null,
  files: File[],
): Promise<string[]> {
  const imported: string[] = [];
  // FR-45: in the user's action, without waiting for the answer.
  if (files.length > 0 && projects !== null) requestPersistence();
  for (const file of files) {
    try {
      if (projects === null) throw new ProjectRequestError({ code: "project.storage_unavailable" });
      const bytes = new Uint8Array(await file.arrayBuffer());
      const { record, report } = await projects.import(file.name, bytes);
      imported.push(record.id);
      const images = report.missingAssets.length + report.damagedAssets.length;
      const lines = [
        ...(images > 0 ? [t("file.import.images", { count: images })] : []),
        ...(report.migrations.length > 0 ? [t("editor.report.migrated")] : []),
      ];
      if (lines.length > 0) {
        toastQueue.add(
          { title: t("file.import.done", { file: file.name }), description: lines.join(" ") },
          { timeout: TOAST_TIMEOUT_MS },
        );
      }
    } catch (error) {
      toastQueue.add(
        { title: t("file.import.failed", { file: file.name }), description: importFailure(error) },
        { timeout: TOAST_TIMEOUT_MS },
      );
    }
  }
  if (imported.length > 1) {
    toastQueue.add(
      { title: t("file.import.several", { count: imported.length }) },
      { timeout: TOAST_TIMEOUT_MS },
    );
  }
  return imported;
}
