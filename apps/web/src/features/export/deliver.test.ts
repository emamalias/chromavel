// @vitest-environment jsdom
// SPEC-EXP-001 T-20, the web part: delivery through the save picker, which opens before
// `Export` is sent; a dismissal sends nothing; the bytes are written only after success; a
// cancellation and a failure write nothing and remove the empty file the picker created,
// not a file that was there; a failed write offers the download; without a picker one
// download of the suggested name. The settings are stored when the export starts,
// restored, and replaced by defaults where the schemas refuse them.

import type {
  EngineClient,
  EngineError,
  Exported,
  ExportProgress,
  ExportRequest,
} from "@chromavel/engine-client";
import { toastQueue } from "@chromavel/ui";
import { afterEach, expect, test, vi } from "vitest";

import { createPreferencesStore } from "../../stores/preferences";
import { createUiStore } from "../../stores/ui";
import {
  abandonExport,
  type ExportFileHandle,
  type ExportJob,
  type ExportPickers,
  lastExport,
  runExport,
} from "./deliver";
import { restoreSettings } from "./settings";
import { JPEG, PNG } from "./test-exporters";

const BYTES = new Uint8Array([137, 80, 78, 71]);

function exported(warnings: EngineError[] = []): Exported {
  return { bytes: BYTES, mediaType: "image/png", extension: "png", size: [20, 10], warnings };
}

interface FakeExport {
  client: Pick<EngineClient, "export">;
  calls: ExportRequest[];
  progress: (progress: ExportProgress) => void;
  resolve: (file: Exported) => void;
  reject: (error: EngineError) => void;
  cancel: ReturnType<typeof vi.fn<() => void>>;
  log: string[];
}

function fakeExport(log: string[] = []): FakeExport {
  const fake = {
    calls: [] as ExportRequest[],
    log,
    cancel: vi.fn<() => void>(),
  } as unknown as FakeExport;
  fake.client = {
    export: (request, onProgress) => {
      log.push("export");
      fake.calls.push(request);
      fake.progress = (progress) => onProgress?.(progress);
      const result = new Promise<Exported>((resolve, reject) => {
        fake.resolve = resolve;
        fake.reject = (error) => {
          reject(Object.assign(new Error(error.code), { error }));
        };
      });
      return { task: 7, result, cancel: fake.cancel };
    },
  };
  return fake;
}

function fakeHandle(log: string[], options: { size?: number; failWrite?: boolean } = {}) {
  const written: Blob[] = [];
  const remove = vi.fn(() => Promise.resolve());
  const handle: ExportFileHandle = {
    name: "chosen.png",
    createWritable: () => {
      log.push("write");
      if (options.failWrite === true) return Promise.reject(new Error("denied"));
      return Promise.resolve({
        write: (blob: Blob) => {
          written.push(blob);
          return Promise.resolve();
        },
        close: () => Promise.resolve(),
      });
    },
    getFile: () => Promise.resolve({ size: options.size ?? 0 }),
    remove,
  };
  return { handle, written, remove };
}

function job(request: Partial<ExportRequest> = {}): ExportJob {
  const settings = restoreSettings([PNG, JPEG], undefined);
  return {
    request: {
      target: { type: "Artboard", id: "n1" },
      scale: 2,
      format: PNG.id,
      options: settings.options[PNG.id] ?? {},
      ...request,
    },
    exporter: PNG,
    designName: "Poster",
    settings: { ...settings, scale: 2 },
  };
}

function toasts(): string[] {
  return toastQueue.visibleToasts.map((toast) => toast.content.title);
}

afterEach(() => {
  for (const toast of toastQueue.visibleToasts) toastQueue.close(toast.key);
});

async function settle(): Promise<void> {
  for (let i = 0; i < 5; i += 1) await Promise.resolve();
}

test("SPEC-EXP-001 t20 the picker opens before Export; the bytes are written after success", async () => {
  const log: string[] = [];
  const fake = fakeExport(log);
  const { handle, written } = fakeHandle(log);
  const picker = vi.fn(() => {
    log.push("picker");
    return Promise.resolve(handle);
  });
  const ui = createUiStore();
  ui.getState().setExportOpen(true);
  const preferences = createPreferencesStore(null);
  const done = runExport(
    { client: fake.client, ui, preferences, pickers: { showSaveFilePicker: picker } },
    job(),
  );
  await settle();
  expect(picker).toHaveBeenCalledWith({
    suggestedName: "Poster@2x.png",
    types: [{ description: "PNG", accept: { "image/png": [".png"] } }],
  });
  expect(log).toEqual(["picker", "export"]);
  // Running: the progress is in the ui store; nothing is written yet.
  expect(ui.getState().exporting).toMatchObject({ phase: "running", stage: "prepare" });
  fake.progress({ fraction: 0.5, stage: "render" });
  expect(ui.getState().exporting).toMatchObject({
    phase: "running",
    fraction: 0.5,
    stage: "render",
  });
  expect(written).toEqual([]);
  // The settings are remembered (FR-32).
  expect(preferences.getState().export).toEqual({
    format: PNG.id,
    scale: 2,
    options: job().settings.options,
  });
  fake.resolve(exported());
  await done;
  expect(log).toEqual(["picker", "export", "write"]);
  const [blob] = written;
  if (blob === undefined) throw new Error("nothing written");
  expect(new Uint8Array(await blob.arrayBuffer())).toEqual(BYTES);
  expect(ui.getState().exporting).toEqual({ phase: "settings" });
  expect(ui.getState().exportOpen).toBe(false);
  expect(toasts()).toEqual(["Exported chosen.png"]);
  expect(lastExport()).toMatchObject({ name: "chosen.png", bytes: BYTES, mediaType: "image/png" });
});

test("SPEC-EXP-001 t20 a dismissed picker sends nothing and stores nothing", async () => {
  const fake = fakeExport();
  const preferences = createPreferencesStore(null);
  const ui = createUiStore();
  const pickers: ExportPickers = {
    showSaveFilePicker: () => Promise.reject(new DOMException("closed", "AbortError")),
  };
  await runExport({ client: fake.client, ui, preferences, pickers }, job());
  expect(fake.calls).toEqual([]);
  expect(preferences.getState().export).toBeUndefined();
  expect(ui.getState().exporting).toEqual({ phase: "settings" });
});

test("SPEC-EXP-001 t20 a cancellation writes nothing and removes the empty file the picker made", async () => {
  const log: string[] = [];
  const fake = fakeExport(log);
  const { handle, written, remove } = fakeHandle(log);
  const ui = createUiStore();
  const done = runExport(
    {
      client: fake.client,
      ui,
      preferences: createPreferencesStore(null),
      pickers: { showSaveFilePicker: () => Promise.resolve(handle) },
    },
    job(),
  );
  await settle();
  const running = ui.getState().exporting;
  if (running.phase !== "running") throw new Error("not running");
  running.cancel();
  expect(fake.cancel).toHaveBeenCalledOnce();
  fake.reject({ code: "export.cancelled", severity: "info" });
  await done;
  expect(written).toEqual([]);
  expect(log).not.toContain("write");
  expect(remove).toHaveBeenCalledOnce();
  // No error: the dialog returns to its settings and says it was cancelled.
  expect(ui.getState().exporting).toEqual({ phase: "settings", cancelled: true });
  expect(toasts()).toEqual([]);
});

test("SPEC-EXP-001 t20 a failure writes nothing, keeps a file that was there and reopens the dialog", async () => {
  const log: string[] = [];
  const fake = fakeExport(log);
  // An existing file chosen to be replaced: it is not empty and keeps its content.
  const { handle, remove } = fakeHandle(log, { size: 1234 });
  const ui = createUiStore();
  const done = runExport(
    {
      client: fake.client,
      ui,
      preferences: createPreferencesStore(null),
      pickers: { showSaveFilePicker: () => Promise.resolve(handle) },
    },
    job(),
  );
  await settle();
  ui.getState().setExportOpen(false);
  fake.reject({ code: "export.out_of_memory", severity: "error" });
  await done;
  expect(log).not.toContain("write");
  expect(remove).not.toHaveBeenCalled();
  expect(ui.getState().exporting).toEqual({
    phase: "failed",
    message: "There is not enough memory for an image of this size. Try a smaller scale.",
    download: null,
  });
  expect(ui.getState().exportOpen).toBe(true);
});

test("SPEC-EXP-001 t20 a failed write offers the bytes as a download", async () => {
  const log: string[] = [];
  const fake = fakeExport(log);
  const { handle } = fakeHandle(log, { failWrite: true });
  const download = vi.fn();
  const ui = createUiStore();
  const done = runExport(
    {
      client: fake.client,
      ui,
      preferences: createPreferencesStore(null),
      pickers: { showSaveFilePicker: () => Promise.resolve(handle) },
      download,
    },
    job(),
  );
  await settle();
  fake.resolve(exported());
  await done;
  const failed = ui.getState().exporting;
  if (failed.phase !== "failed") throw new Error("not failed");
  expect(failed.message).toBe("The file could not be written.");
  expect(download).not.toHaveBeenCalled();
  failed.download?.();
  expect(download).toHaveBeenCalledWith(BYTES, "Poster@2x.png", "image/png");
  expect(ui.getState().exporting).toEqual({ phase: "settings" });
  expect(toasts()).toEqual(["Exported Poster@2x.png"]);
});

test("SPEC-EXP-001 t20 without a picker one download of the suggested name; warnings follow", async () => {
  const fake = fakeExport();
  const download = vi.fn();
  const ui = createUiStore();
  const done = runExport(
    { client: fake.client, ui, preferences: createPreferencesStore(null), pickers: {}, download },
    job({ scale: 1 }),
  );
  await settle();
  // The export starts at once (FR-12).
  expect(fake.calls).toHaveLength(1);
  fake.resolve(
    exported([
      { code: "export.missing_assets", severity: "warning", params: { count: 2 } },
      { code: "export.missing_fonts", severity: "warning", params: { count: 1 } },
    ]),
  );
  await done;
  expect(download).toHaveBeenCalledOnce();
  expect(download).toHaveBeenCalledWith(BYTES, "Poster.png", "image/png");
  // The newest toast first: the warnings follow the file's.
  expect(toasts()).toEqual([
    "2 missing images were exported as placeholders. 1 text was exported with a substitute font.",
    "Exported Poster.png",
  ]);
});

test("SPEC-EXP-001 section 9 leaving the editor cancels the export and drops its outcome", async () => {
  const fake = fakeExport();
  const download = vi.fn();
  const ui = createUiStore();
  ui.getState().setExportOpen(true);
  const done = runExport(
    { client: fake.client, ui, preferences: createPreferencesStore(null), pickers: {}, download },
    job(),
  );
  await settle();
  abandonExport(ui);
  expect(fake.cancel).toHaveBeenCalledOnce();
  fake.reject({ code: "export.cancelled", severity: "info" });
  await done;
  expect(ui.getState().exporting).toEqual({ phase: "settings" });
  expect(ui.getState().exportOpen).toBe(false);
  expect(download).not.toHaveBeenCalled();
});

test("SPEC-EXP-001 t20 stored settings are restored, and refused values replaced by defaults", () => {
  expect(restoreSettings([PNG, JPEG], undefined)).toEqual({
    format: PNG.id,
    scale: 1,
    options: { [PNG.id]: PNG.defaults, [JPEG.id]: JPEG.defaults },
  });
  expect(
    restoreSettings([PNG, JPEG], {
      format: JPEG.id,
      scale: 1.25,
      options: {
        [JPEG.id]: {
          "chromavel.export.jpeg.quality": 75,
          "chromavel.export.jpeg.background": [0, 0, 0, 1],
        },
        [PNG.id]: { "chromavel.export.png.compression": "small" },
      },
    }),
  ).toEqual({
    format: JPEG.id,
    scale: 1.25,
    options: {
      [PNG.id]: { ...PNG.defaults, "chromavel.export.png.compression": "small" },
      [JPEG.id]: {
        "chromavel.export.jpeg.quality": 75,
        "chromavel.export.jpeg.background": [0, 0, 0, 1],
      },
    },
  });
  // What the schemas refuse: an unknown format, a scale outside FR-1, quality 0, 101 and
  // 89.5, a translucent JPEG background, an unknown choice, a wrong kind, an unknown option.
  const refused = restoreSettings([PNG, JPEG], {
    format: "chromavel.export.webp",
    scale: 4.5,
    options: {
      [JPEG.id]: {
        "chromavel.export.jpeg.quality": 89.5,
        "chromavel.export.jpeg.background": [0, 0, 0, 0.5],
        "chromavel.export.jpeg.progressive": true,
      },
      [PNG.id]: {
        "chromavel.export.png.compression": "huge",
        "chromavel.export.png.transparent": "yes",
      },
    },
  });
  expect(refused).toEqual({
    format: PNG.id,
    scale: 1,
    options: { [PNG.id]: PNG.defaults, [JPEG.id]: JPEG.defaults },
  });
  for (const quality of [0, 101]) {
    expect(
      restoreSettings([JPEG], {
        format: JPEG.id,
        scale: 2,
        options: { [JPEG.id]: { "chromavel.export.jpeg.quality": quality } },
      }).options[JPEG.id],
    ).toEqual(JPEG.defaults);
  }
  expect(restoreSettings([], undefined)).toEqual({ format: "", scale: 1, options: {} });
});
