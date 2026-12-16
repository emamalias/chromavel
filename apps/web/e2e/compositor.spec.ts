// The compositor's golden scenes in browsers (SPEC-RND-001 T-13), in the test-hooks build,
// which serves `/dev/compositor`: each scene script is drawn by the compositor in the
// browser and compared with the golden reference of the software adapter by `chromavel
// compare --tolerance cross-backend` (built by `just test-e2e`). WebGL2 runs everywhere
// it is available (SwiftShader in CI's Chromium); WebGPU only where the browser offers
// it (Chromium with CHROMAVEL_E2E_GPU=1 on a machine with a GPU).
import { spawnSync } from "node:child_process";
import { readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import type { CompositorJob } from "@chromavel/engine-client";
import { expect, type Page, test } from "@playwright/test";

import { encodePng } from "./png";

const ROUTE = "/dev/compositor";
const CLI = fileURLToPath(new URL("../../../target/debug/chromavel", import.meta.url));
const GOLDEN = new URL("../../../tests/golden/", import.meta.url);

/** Golden references, their scene scripts and how `crates/chromavel-cli/tests/golden.rs` draws them. */
const CASES: { name: string; scene: string; job: (script: string) => CompositorJob }[] = [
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
  ].map((name) => ({
    name,
    scene: name,
    job: (script: string): CompositorJob => ({
      kind: "screen",
      script,
      widthPx: 256,
      heightPx: 256,
      devicePixelRatio: 1,
    }),
  })),
  ...(
    [
      ["hidpi-1x", 1],
      ["hidpi-1.5x", 1.5],
      ["hidpi-2x", 2],
    ] as const
  ).map(([name, ratio]) => ({
    name,
    scene: "hidpi",
    job: (script: string): CompositorJob => ({
      kind: "screen",
      script,
      widthPx: Math.round(128 * ratio),
      heightPx: Math.round(128 * ratio),
      devicePixelRatio: ratio,
    }),
  })),
  // SPEC-TYP-001 T-7 – T-9 with the bundled fonts: the text scenes and their sizes in
  // CSS pixels, as `golden.rs` draws them.
  ...(
    [
      ["text-latin", 400],
      ["text-scripts", 400],
      ["text-missing", 256],
      ["text-zoom-25", 256],
      ["text-zoom-800", 256],
    ] as const
  ).map(([name, size]) => ({
    name,
    scene: name,
    job: (script: string): CompositorJob => ({
      kind: "screen",
      script,
      widthPx: size,
      heightPx: size,
      devicePixelRatio: 1,
    }),
  })),
  {
    name: "export-transparent",
    scene: "export",
    job: (script) => ({ kind: "export", script, scale: 2 }),
  },
];

/** Opens the route on `backend`; skips where the browser offers no such backend. */
async function open(page: Page, backend: "webgl2" | "webgpu"): Promise<string> {
  await page.goto(`${ROUTE}?backend=${backend}`);
  const status = page.getByTestId("compositor-status");
  await expect(status).toHaveText(/^(Ready|The renderer stopped)\.$/, { timeout: 20_000 });
  if ((await status.textContent()) !== "Ready.") {
    const detail = await page.getByTestId("compositor-failure-detail").textContent();
    // Chromium always has WebGL2 through SwiftShader, so WebGL2 never skips there.
    test.skip(
      backend === "webgpu" || page.context().browser()?.browserType().name() !== "chromium",
      `No ${backend} in a worker in this environment: ${detail ?? "no detail"}`,
    );
    throw new Error(`The renderer stopped: ${detail ?? "no detail"}`);
  }
  return (await page.getByTestId("compositor.fact.backend").textContent()) ?? "";
}

for (const backend of ["webgl2", "webgpu"] as const) {
  test(`t13 the golden scenes on ${backend} match the references`, async ({ page }, testInfo) => {
    expect(await open(page, backend)).toBe(backend);
    const failures: string[] = [];
    for (const { name, scene, job } of CASES) {
      const script = await readFile(new URL(`scenes/${scene}.json`, GOLDEN), "utf8");
      const image = await page.evaluate(async (drawn) => {
        const hooks = window.chromavelCompositor;
        if (hooks === undefined) throw new Error("no compositor hooks");
        return hooks.draw(drawn);
      }, job(script));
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
      expect(
        result.error,
        `run ${CLI}: build it with cargo build -p chromavel-cli`,
      ).toBeUndefined();
      // Printed for the tolerance calibration in testing-strategy.md.
      console.log(
        `${testInfo.project.name} (${backend}) ${name}: ${result.stdout}${result.stderr}`,
      );
      if (result.status !== 0) failures.push(`${name}: ${result.stderr || result.stdout}`);
    }
    expect(failures).toEqual([]);
  });
}
