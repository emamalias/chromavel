// @vitest-environment jsdom
// SPEC-EDT-009 T-14 in part, project files in the interface: "Save to file…" through the
// save picker, again through the kept handle without a picker, the picker again when the
// kept file can no longer be written, a closed picker, the download where there is no
// picker, the busy count; "Open file…" through the open picker and the file input; the
// import messages of FR-53 (T-11's codes named with the file) and the count of several.

import { ProjectRequestError } from "@chromavel/engine-client";
import { toastQueue } from "@chromavel/ui";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { createUiStore } from "../stores/ui";
import {
  chooseProjectFiles,
  type FilePickers,
  importProjectFiles,
  type SaveHandle,
  saveToFile,
} from "./project-files";

const FILE = new Uint8Array([80, 75, 3, 4]);

function contents(): { title: string; description?: string }[] {
  return toastQueue.visibleToasts.map((toast) => toast.content);
}

function closeToasts(): void {
  for (const toast of toastQueue.visibleToasts) toastQueue.close(toast.key);
}

let clicked: HTMLAnchorElement[] = [];

beforeEach(() => {
  clicked = [];
  URL.createObjectURL = vi.fn(() => "blob:file");
  URL.revokeObjectURL = vi.fn();
  vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (
    this: HTMLAnchorElement,
  ) {
    clicked.push(this);
  });
});

afterEach(() => {
  closeToasts();
  vi.restoreAllMocks();
});

function handle(name: string, fail = false): SaveHandle & { written: Blob[] } {
  const written: Blob[] = [];
  return {
    name,
    written,
    createWritable: () =>
      fail
        ? Promise.reject(new DOMException("gone", "NotFoundError"))
        : Promise.resolve({
            write: (data: Blob) => {
              written.push(data);
              return Promise.resolve();
            },
            close: () => Promise.resolve(),
          }),
  };
}

function session(missing = 0) {
  return { copy: vi.fn(() => Promise.resolve({ file: FILE, missing })) };
}

test("SPEC-EDT-009 t14 save to file through the picker, then through the kept handle", async () => {
  const ui = createUiStore();
  const chosen = handle("Poster.chromavel");
  const showSaveFilePicker = vi.fn(() => Promise.resolve(chosen));
  const pickers: FilePickers = { showSaveFilePicker };
  const editing = session();
  const busy: number[] = [];
  ui.subscribe((state) => busy.push(state.preparingFile));

  await saveToFile({ session: editing, name: "Poster: final?", ui, pickers });
  expect(showSaveFilePicker).toHaveBeenCalledWith(
    expect.objectContaining({ suggestedName: "Poster- final-.chromavel" }),
  );
  expect(chosen.written).toHaveLength(1);
  const written = chosen.written[0];
  expect(written === undefined ? null : new Uint8Array(await written.arrayBuffer())).toEqual(FILE);
  expect(contents()).toEqual([{ title: "Saved to Poster.chromavel" }]);
  expect(busy).toEqual([1, 0]);
  expect(clicked).toEqual([]);

  // FR-48: the same session writes the same file again, without a picker.
  await saveToFile({ session: editing, name: "Poster: final?", ui, pickers });
  expect(showSaveFilePicker).toHaveBeenCalledOnce();
  expect(chosen.written).toHaveLength(2);

  // Another session has no handle yet.
  await saveToFile({ session: session(), name: "Other", ui, pickers });
  expect(showSaveFilePicker).toHaveBeenCalledTimes(2);
});

test("SPEC-EDT-009 t14 a kept file that cannot be written is forgotten and the picker asks again", async () => {
  const ui = createUiStore();
  const first = handle("Old.chromavel");
  const second = handle("New.chromavel");
  const showSaveFilePicker = vi
    .fn<() => Promise<SaveHandle>>()
    .mockResolvedValueOnce(first)
    .mockResolvedValueOnce(second);
  const pickers = { showSaveFilePicker };
  const editing = session();
  await saveToFile({ session: editing, name: "Design", ui, pickers });
  // The file was moved: its handle now fails.
  first.createWritable = () => Promise.reject(new DOMException("moved", "NotFoundError"));
  await saveToFile({ session: editing, name: "Design", ui, pickers });
  expect(showSaveFilePicker).toHaveBeenCalledTimes(2);
  expect(second.written).toHaveLength(1);
  expect(contents().map((toast) => toast.title)).toContain("Saved to New.chromavel");
});

test("SPEC-EDT-009 t14 a closed picker does nothing; a file that cannot be written says so", async () => {
  const ui = createUiStore();
  const editing = session();
  await saveToFile({
    session: editing,
    name: "Design",
    ui,
    pickers: {
      showSaveFilePicker: () => Promise.reject(new DOMException("closed", "AbortError")),
    },
  });
  expect(editing.copy).not.toHaveBeenCalled();
  expect(contents()).toEqual([]);

  await saveToFile({
    session: editing,
    name: "Design",
    ui,
    pickers: { showSaveFilePicker: () => Promise.resolve(handle("Locked.chromavel", true)) },
  });
  expect(contents()).toEqual([{ title: "The file could not be written." }]);
  expect(ui.getState().preparingFile).toBe(0);
});

test("SPEC-EDT-009 t14 without a picker the file is downloaded under the design's name", async () => {
  const ui = createUiStore();
  await saveToFile({ session: session(2), name: "", ui, pickers: {} });
  expect(clicked.map((link) => link.download)).toEqual(["Untitled design.chromavel"]);
  expect(contents()).toEqual([
    {
      title: "Saved to Untitled design.chromavel",
      description: "2 images could not be included",
    },
  ]);

  // A picker refused outside the user's action falls back to the download as well.
  await saveToFile({
    session: session(),
    name: "Late",
    ui,
    pickers: {
      showSaveFilePicker: () => Promise.reject(new DOMException("no gesture", "SecurityError")),
    },
  });
  expect(clicked.map((link) => link.download)).toContain("Late.chromavel");
});

test("SPEC-EDT-009 t14 a failed build of the file is shown with its reason", async () => {
  const ui = createUiStore();
  const failing = {
    copy: () => Promise.reject(new ProjectRequestError({ code: "project.too_large" })),
  };
  await saveToFile({ session: failing, name: "Huge", ui, pickers: {} });
  expect(contents()).toEqual([
    { title: "This design is too large to save as one file in the browser." },
  ]);
  expect(clicked).toEqual([]);
});

test("SPEC-EDT-009 t14 open file through the open picker or the file input", async () => {
  const file = new File([FILE], "A.chromavel");
  const picked = await chooseProjectFiles({
    showOpenFilePicker: () => Promise.resolve([{ getFile: () => Promise.resolve(file) }]),
  });
  expect(picked).toEqual([file]);
  expect(
    await chooseProjectFiles({
      showOpenFilePicker: () => Promise.reject(new DOMException("closed", "AbortError")),
    }),
  ).toEqual([]);

  // Elsewhere a file input of `.chromavel` files.
  const inputs: HTMLInputElement[] = [];
  vi.spyOn(HTMLInputElement.prototype, "click").mockImplementation(function (
    this: HTMLInputElement,
  ) {
    inputs.push(this);
  });
  const chosen = chooseProjectFiles({});
  const [input] = inputs;
  expect(input?.accept).toBe(".chromavel");
  expect(input?.multiple).toBe(true);
  const file2 = new File([FILE], "B.chromavel");
  if (input !== undefined) {
    Object.defineProperty(input, "files", { value: [file2] });
    input.dispatchEvent(new Event("change"));
  }
  expect(await chosen).toEqual([file2]);
});

test("SPEC-EDT-009 t14 import messages name the file and the reason (FR-53)", async () => {
  const records = new Map<string, { report: object } | Error>([
    [
      "good.chromavel",
      { report: { migrations: [], missingAssets: [], damagedAssets: [], clean: true } },
    ],
    [
      "old.chromavel",
      {
        report: { migrations: [0], missingAssets: ["a"], damagedAssets: ["b"], clean: false },
      },
    ],
    ["notes.chromavel", new ProjectRequestError({ code: "format.not_a_project" })],
    ["cut.chromavel", new ProjectRequestError({ code: "format.corrupt" })],
    [
      "future.chromavel",
      new ProjectRequestError({
        code: "format.too_new",
        params: { fileVersion: 999, supportedVersion: 1 },
      }),
    ],
  ]);
  let next = 0;
  const projects = {
    import: vi.fn((name: string) => {
      const found = records.get(name);
      if (found === undefined) return Promise.reject(new Error(`no ${name}`));
      if (found instanceof Error) return Promise.reject(found);
      next += 1;
      return Promise.resolve({ record: { id: `p${String(next)}` }, report: found.report });
    }),
  } as unknown as Parameters<typeof importProjectFiles>[0];
  const files = (...names: string[]) => names.map((name) => new File([FILE], name));

  expect(await importProjectFiles(projects, files("good.chromavel"))).toEqual(["p1"]);
  // A clean file needs no message: it opens.
  expect(contents()).toEqual([]);

  const imported = await importProjectFiles(
    projects,
    files("old.chromavel", "notes.chromavel", "cut.chromavel"),
  );
  expect(imported).toEqual(["p2"]);
  expect(contents()).toEqual(
    expect.arrayContaining([
      {
        title: "Opened old.chromavel",
        description:
          "2 images were missing or damaged in the file. It was updated from an older version of Chromavel.",
      },
      { title: "notes.chromavel can't be opened", description: "It is not a Chromavel design." },
      { title: "cut.chromavel can't be opened", description: "The file is damaged." },
    ]),
  );
  closeToasts();

  expect(await importProjectFiles(projects, files("future.chromavel"))).toEqual([]);
  expect(contents()).toEqual([
    {
      title: "future.chromavel can't be opened",
      description:
        "It was saved by a newer version of Chromavel (format version 999); this version opens up to format version 1.",
    },
  ]);
  closeToasts();

  // Several imported: they are counted, and the caller opens none.
  expect(
    await importProjectFiles(projects, files("good.chromavel", "good.chromavel")),
  ).toHaveLength(2);
  expect(contents()).toEqual([{ title: "2 designs were added to your designs" }]);
  closeToasts();

  // Without storage nothing is read.
  await importProjectFiles(null, files("good.chromavel"));
  expect(contents()).toEqual([
    {
      title: "good.chromavel can't be opened",
      description: "Designs can't be stored in this browser window.",
    },
  ]);
});
