// The compositor's golden scenes in browsers (SPEC-RND-001 T-13), through the editor's
// session in the test-hooks build: each scene script is replayed as commands in the live
// session (fonts and images through the browser's host), the canvas is set to the scene's
// size and exact view, and its frame is read back once the session has settled. The CLI
// (built by `just test-e2e`) compares it with the golden reference of the software adapter
// with `chromavel compare --tolerance cross-backend`. The session picks its backend: WebGPU
// where the browser offers it (Chromium with CHROMAVEL_E2E_GPU=1 on a machine with a GPU),
// WebGL2 otherwise (SwiftShader in CI's Chromium). TD-42: after a lost WebGL2 context the
// canvas draws a scene that still matches its reference. SPEC-IMG-001 T-10: the `image-invert`
// scenes and the `adjust-*` scenes of the six basic adjustments. SPEC-EDT-011 T-15: the
// overlay scenes of the grids, the guides and a snapped move, with their `input` steps.
import { spawnSync } from "node:child_process";
import { writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import type { CaptureRequest } from "@chromavel/engine-client";
import type { TestInfo } from "@playwright/test";

import { expect, type Page, test } from "./fixtures";
import { encodePng } from "./png";
import { capture, GOLDEN, type Image, replay, type View } from "./scenes";
import { newDesign } from "./shell";

const CLI = fileURLToPath(new URL("../../../target/debug/chromavel", import.meta.url));

/** A golden reference, its scene script and what `crates/chromavel-cli/tests/golden.rs` draws. */
interface Case {
  name: string;
  scene: string;
  capture: (view: View) => CaptureRequest;
  /** The scene's selection and interaction stay, and the frame shows the overlay. */
  overlay?: boolean;
  /**
   * How many pixels may differ beyond the cross-backend tolerance, on the unaliased edge of
   * a turned artboard's background (TD-54): backends cover those pixels differently.
   */
  unaliasedEdgePixels?: number;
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
    // SPEC-IMG-001 T-10's M4.1 part: the test adjustment `invert`, only in the test-hooks build.
    "image-invert",
    "image-invert-25",
    "shapes",
    "caps-joins",
    "shape-edges",
    "shape-transforms",
    // SPEC-EDT-012 T-16: a page added by the script, drawn because it is active.
    "page-second",
    // SPEC-EDT-012 T-16: a rectangle dragged from one artboard into a rotated one.
    "artboards-reparent",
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
  // SPEC-IMG-001 T-10's M4.2 part: the six basic adjustments, registered in every build, at
  // the sizes `golden.rs` draws.
  ...(
    [
      ["adjust-exposure", 608],
      ["adjust-temperature", 608],
      ["adjust-tint", 608],
      ["adjust-contrast", 608],
      ["adjust-brightness", 608],
      ["adjust-saturation", 608],
      ["adjust-hue", 608],
      ["adjust-order", 472],
    ] as const
  ).map(([name, size]) => ({ name, scene: name, capture: screen(size) })),
  // SPEC-EDT-011 T-15: the view aids and smart guides in the overlay, as `golden.rs`
  // draws them (`check_overlay_scene`).
  ...["overlay-grid", "overlay-pixel-grid", "overlay-guides", "overlay-snap"].map((name) => ({
    name,
    scene: name,
    capture: screen(256),
    overlay: true,
    // `overlay-grid`'s second artboard is turned by 30 degrees, and Chromium's WebGL2 covers
    // 4 pixels of its background's edge differently from Lavapipe (TD-54).
    ...(name === "overlay-grid" ? { unaliasedEdgePixels: 8 } : {}),
  })),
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

/** Compares `image` with the reference `name`; the failure, or `null`. */
async function compare(
  testInfo: TestInfo,
  name: string,
  image: Image,
  unaliasedEdgePixels = 0,
): Promise<string | null> {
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
  if (result.status === 0) return null;
  const report = result.stderr || result.stdout;
  const differing = /(\d+) of \d+ pixels differ/.exec(report)?.[1];
  if (differing !== undefined && Number(differing) <= unaliasedEdgePixels) return null;
  return `${name}: ${report}`;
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
  for (const [index, entry] of CASES.entries()) {
    const { name, scene, capture: request, overlay, unaliasedEdgePixels } = entry;
    const view = await replay(page, scene, overlay);
    const image =
      index === 0 ? await firstCapture(page, request(view)) : await capture(page, request(view));
    const failure = await compare(testInfo, name, image, unaliasedEdgePixels);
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
