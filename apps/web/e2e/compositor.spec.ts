// The compositor's golden scenes in browsers (SPEC-RND-001 T-13), through the editor's
// session in the test-hooks build: each scene script is replayed as commands in the live
// session (fonts and images through the browser's host), the canvas is set to the scene's
// size and exact view, and its frame is read back once the session has settled. The CLI
// (built by `just test-e2e`) compares it with the golden reference of the software adapter
// with `chromavel compare --tolerance cross-backend`. The session picks its backend: WebGPU
// where the browser offers it (Chromium with CHROMAVEL_E2E_GPU=1 on a machine with a GPU),
// WebGL2 otherwise (SwiftShader in CI's Chromium). TD-42: after a lost WebGL2 context the
// canvas draws a scene that still matches its reference.
import { spawnSync } from "node:child_process";
import { readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import type { CaptureRequest } from "@chromavel/engine-client";
import type { TestInfo } from "@playwright/test";

import { expect, type Page, test } from "./fixtures";
import { encodePng } from "./png";
import { newDesign } from "./shell";

const CLI = fileURLToPath(new URL("../../../target/debug/chromavel", import.meta.url));
const GOLDEN = new URL("../../../tests/golden/", import.meta.url);
/** The pasteboard of the references: the renderer's default, not the theme's. */
const PASTEBOARD = [0xe5 / 255, 0xe5 / 255, 0xe5 / 255, 1];

/** A read-back image as it crosses from the page: premultiplied RGBA8. */
interface Image {
  width: number;
  height: number;
  rgba: number[];
}

interface View {
  origin: [number, number];
  zoom: number;
}

/** A golden reference, its scene script and what `crates/chromavel-cli/tests/golden.rs` draws. */
interface Case {
  name: string;
  scene: string;
  capture: (view: View) => CaptureRequest;
}

/** The canvas `size` CSS pixels square at `ratio`, at the scene's view. */
function screen(size: number, ratio = 1): (view: View) => CaptureRequest {
  return (view) => ({ kind: "screen", size: [size, size], devicePixelRatio: ratio, ...view });
}

const CASES: Case[] = [
  ...[
    "order",
    "nested-transforms",
    "clipping",
    "group-opacity",
    "premultiplied",
    "image-100",
    "image-25",
    "image-400",
    "shapes",
    "caps-joins",
    "shape-edges",
    "shape-transforms",
  ].map((name) => ({ name, scene: name, capture: screen(256) })),
  ...(
    [
      ["hidpi-1x", 1],
      ["hidpi-1.5x", 1.5],
      ["hidpi-2x", 2],
    ] as const
  ).map(([name, ratio]) => ({ name, scene: "hidpi", capture: screen(128, ratio) })),
  // SPEC-TYP-001 T-7 – T-9 with the bundled fonts, at the sizes `golden.rs` draws.
  ...(
    [
      ["text-latin", 400],
      ["text-scripts", 400],
      ["text-missing", 256],
      ["text-zoom-25", 256],
      ["text-zoom-800", 256],
    ] as const
  ).map(([name, size]) => ({ name, scene: name, capture: screen(size) })),
  {
    name: "export-transparent",
    scene: "export",
    capture: (): CaptureRequest => ({ kind: "export", scale: 2 }),
  },
];

/** Opens the editor of the test-hooks build and waits for its test hooks. */
async function openEditor(page: Page): Promise<void> {
  await newDesign(page);
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
}

/**
 * Replays the scene script `scene` in the live session: each command is dispatched, `bind`
 * names its created IDs, `"@name"` and `"@page"` stand for them, and an `ImportImage`'s
 * base64 bytes are decoded. Returns the scene's view.
 */
async function replay(page: Page, scene: string): Promise<View> {
  const script = await readFile(new URL(`scenes/${scene}.json`, GOLDEN), "utf8");
  return page.evaluate(
    async ({ json, pasteboard }) => {
      const hooks = window.chromavelTestHooks;
      if (hooks === undefined) throw new Error("no test hooks");
      type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
      const parsed = JSON.parse(json) as {
        view: View;
        steps: { command?: Json; bind?: string[] }[];
      };
      const bindings = new Map<string, string>();
      const substitute = (value: Json): Json => {
        if (typeof value === "string" && value.startsWith("@")) {
          const id = bindings.get(value.slice(1));
          if (id === undefined) throw new Error(`unknown binding ${value}`);
          return id;
        }
        if (Array.isArray(value)) return value.map(substitute);
        if (value !== null && typeof value === "object") {
          return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, substitute(v)]));
        }
        return value;
      };
      for (const [index, step] of parsed.steps.entries()) {
        if (step.command === undefined) throw new Error(`step ${String(index)} has no command`);
        const command = substitute(step.command) as Record<string, unknown>;
        if (command.type === "ImportImage" && typeof command.bytes === "string") {
          command.bytes = Uint8Array.from(atob(command.bytes), (c) => c.charCodeAt(0));
        }
        const outcome = await hooks.dispatch(command as never);
        for (const [i, name] of (step.bind ?? []).entries()) {
          const id = outcome.created[i];
          if (id !== undefined) bindings.set(name, id);
        }
        const page = hooks.stores().DocumentInfo?.pages[0]?.id;
        if (page !== undefined) bindings.set("page", page);
      }
      // The references hold content alone: nothing selected, so no selection overlay
      // (SPEC-EDT-002 FR-15) over the inserted nodes.
      await hooks.dispatch({ type: "Select", ids: [], mode: "Replace" });
      await hooks.dispatch({ type: "SetPasteboard", color: pasteboard as never });
      return parsed.view;
    },
    { json: script, pasteboard: PASTEBOARD },
  );
}

async function capture(page: Page, request: CaptureRequest): Promise<Image> {
  return page.evaluate(async (drawn) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const { width, height, rgba } = await hooks.capture(drawn);
    return { width, height, rgba: Array.from(rgba) };
  }, request);
}

/** Compares `image` with the reference `name`; the failure, or `null`. */
async function compare(testInfo: TestInfo, name: string, image: Image): Promise<string | null> {
  const actual = testInfo.outputPath(`${name}-actual.png`);
  await writeFile(actual, encodePng(image.width, image.height, image.rgba));
  const result = spawnSync(
    CLI,
    [
      "compare",
      fileURLToPath(new URL(`${name}.png`, GOLDEN)),
      actual,
      "--tolerance",
      "cross-backend",
      "--difference",
      testInfo.outputPath(`${name}-difference.png`),
    ],
    { encoding: "utf8" },
  );
  expect(result.error, `run ${CLI}: build it with cargo build -p chromavel-cli`).toBeUndefined();
  // Printed for the tolerance calibration in testing-strategy.md.
  console.log(`${testInfo.project.name} ${name}: ${result.stdout}${result.stderr}`);
  return result.status === 0 ? null : `${name}: ${result.stderr || result.stdout}`;
}

/**
 * Captures the first case, skipping where the browser starts no renderer; Chromium always
 * has WebGL2 through SwiftShader, so it never skips.
 */
async function firstCapture(page: Page, request: CaptureRequest): Promise<Image> {
  try {
    return await capture(page, request);
  } catch (error) {
    const detail = error instanceof Error ? error.message : String(error);
    test.skip(
      detail.includes("no renderer") &&
        page.context().browser()?.browserType().name() !== "chromium",
      `No renderer in this environment: ${detail}`,
    );
    throw error;
  }
}

test("t13 the golden scenes drawn through the session match the references", async ({
  page,
}, testInfo) => {
  test.setTimeout(120_000);
  await openEditor(page);
  const failures: string[] = [];
  for (const [index, { name, scene, capture: request }] of CASES.entries()) {
    const view = await replay(page, scene);
    const image =
      index === 0 ? await firstCapture(page, request(view)) : await capture(page, request(view));
    const failure = await compare(testInfo, name, image);
    if (failure !== null) failures.push(failure);
  }
  expect(failures).toEqual([]);
});

test("td42 the canvas draws again after its WebGL2 context is lost", async ({ page }, testInfo) => {
  await openEditor(page);
  const view = await replay(page, "shapes");
  const request = screen(256)(view);
  await firstCapture(page, request);
  const lost = await page.evaluate(async () => {
    try {
      await window.chromavelTestHooks?.loseContext();
      return null;
    } catch (error) {
      return error instanceof Error ? error.message : String(error);
    }
  });
  // WebGPU canvases have no WebGL2 context to lose.
  test.skip(lost === "no WebGL2 context", "the session renders with WebGPU");
  expect(lost).toBeNull();
  expect(await compare(testInfo, "shapes", await capture(page, request))).toBeNull();
});
