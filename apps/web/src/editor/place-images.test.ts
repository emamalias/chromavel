// @vitest-environment jsdom
// SPEC-EDT-004 T-11 (placement half): cascade offsets, file filtering for drop and paste,
// one message per error code and for downscaling, one `ImportImage` per file in order, and
// the busy count while placing (FR-20 – FR-25).
import {
  type Command,
  type EngineClient,
  type EngineError,
  EngineRequestError,
} from "@chromavel/engine-client";
import { toastQueue } from "@chromavel/ui";
import { afterEach, expect, test } from "vitest";
import { createStore } from "zustand/vanilla";

import { createUiStore } from "../stores/ui";
import {
  cascade,
  downscaledMessage,
  droppedFiles,
  failureMessage,
  pastedImages,
  placeImages,
} from "./place-images";

afterEach(() => {
  for (const toast of toastQueue.visibleToasts) toastQueue.close(toast.key);
});

function transfer(files: File[]): DataTransfer {
  return { files, types: ["Files"] } as unknown as DataTransfer;
}

const png = new File([new Uint8Array([1, 2, 3])], "photo.png", { type: "image/png" });
const text = new File(["hello"], "notes.txt", { type: "text/plain" });

test("t11 cascade offsets are 24 CSS px right and down per file", () => {
  expect(cascade([100, 50], 0)).toEqual([100, 50]);
  expect(cascade([100, 50], 2)).toEqual([148, 98]);
});

test("t11 a drop takes every file, a paste only image files", () => {
  expect(droppedFiles(transfer([png, text]))).toEqual([png, text]);
  expect(pastedImages(transfer([png, text]))).toEqual([png]);
  expect(pastedImages(null)).toEqual([]);
});

test("t11 a message per error code, naming the file", () => {
  expect(failureMessage("asset.unsupported_format", "a.txt")).toBe(
    "a.txt could not be placed: it is not a supported image type.",
  );
  expect(failureMessage("asset.too_large", "a.png")).toBe(
    "a.png could not be placed: it is too large.",
  );
  expect(failureMessage("asset.decode_failed", "a.png")).toBe(
    "a.png could not be placed: the file is damaged.",
  );
  expect(failureMessage("asset.storage_failed", "a.png")).toBe(
    "a.png could not be placed: it could not be stored.",
  );
  expect(failureMessage("bridge.timeout", "a.png")).toBe("a.png could not be placed.");
  const notice: EngineError = {
    code: "asset.downscaled",
    severity: "info",
    params: { width: 20000, height: 10000, workingWidth: 8192, workingHeight: 4096 },
  };
  expect(downscaledMessage(notice)).toBe(
    "An image of 20,000 × 10,000 pixels is shown at 8,192 × 4,096; the original is kept.",
  );
});

function client(fail: (name: string) => string | null, readOnly = false) {
  const dispatched: Command[] = [];
  let release: () => void = () => undefined;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  const engine = {
    status: "ready",
    viewModels: {
      documentInfo: createStore(() => ({ revision: 0, state: { readOnly } })),
      viewport: createStore(() => ({ revision: 0, state: { canvasSize: [800, 600] } })),
    },
    dispatch: async (command: Command) => {
      dispatched.push(command);
      await gate;
      const code = command.type === "ImportImage" ? fail(command.name) : null;
      if (code !== null) throw new EngineRequestError({ code, severity: "error" });
      return { type: "CommandOutcome", created: ["1"] };
    },
  } as unknown as EngineClient;
  return {
    engine,
    dispatched,
    release: () => {
      release();
    },
  };
}

test("t11 one ImportImage per file in order, cascaded from a point; failures toast", async () => {
  const ui = createUiStore();
  const { engine, dispatched, release } = client((name) =>
    name === "notes.txt" ? "asset.unsupported_format" : null,
  );
  const second = new File([new Uint8Array([4])], "second.png", { type: "image/png" });
  const placing = placeImages(engine, ui, [png, text, second], [10, 20]);
  await expect.poll(() => dispatched.length).toBe(3);
  expect(ui.getState().placing).toBe(1);
  expect(dispatched.map((command) => command.type === "ImportImage" && command.canvas)).toEqual([
    [10, 20],
    [34, 44],
    [58, 68],
  ]);
  expect(dispatched.map((command) => command.type === "ImportImage" && command.name)).toEqual([
    "photo.png",
    "notes.txt",
    "second.png",
  ]);
  const first = dispatched[0];
  expect(first?.type === "ImportImage" && Array.from(first.bytes)).toEqual([1, 2, 3]);
  release();
  await placing;
  expect(ui.getState().placing).toBe(0);
  expect(toastQueue.visibleToasts.map((toast) => toast.content)).toEqual([
    { title: "notes.txt could not be placed: it is not a supported image type." },
  ]);
});

test("t11 the picker and paste place at the canvas center; read-only places nothing", async () => {
  const ui = createUiStore();
  const editable = client(() => null);
  editable.release();
  await placeImages(editable.engine, ui, [png]);
  expect(editable.dispatched).toMatchObject([{ type: "ImportImage", canvas: [400, 300] }]);
  const readOnly = client(() => null, true);
  await placeImages(readOnly.engine, ui, [png]);
  expect(readOnly.dispatched).toEqual([]);
});
