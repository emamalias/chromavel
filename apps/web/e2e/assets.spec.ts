// SPEC-AST-001 in browsers (T-0154): the OPFS asset store passes the store conformance
// cases (T-12) in the job worker, and `ImportImage` runs as a host request through the
// engine worker, the main thread and the job worker: the same file imported twice stores
// one asset, the stored bytes decode, and a corrupt file fails with a code and changes
// nothing (FR-13). Against the test-hooks build.
import { readFileSync } from "node:fs";

import { expect, type Page, test } from "./fixtures";

// Playwright's WebKit runs in an ephemeral session, where WebKit offers no Origin
// Private File System (`getDirectory` fails with `UnknownError`), as in Safari's
// private windows (KL-22). Safari's regular windows are part of the manual check, T-0096.
test.skip(
  ({ browserName }) => browserName === "webkit",
  "no OPFS in WebKit's ephemeral sessions (KL-22)",
);

/** The 64 × 64 test image of the image golden scenes. */
const PNG: number[] = [
  ...Buffer.from(
    (
      JSON.parse(
        readFileSync(
          new URL("../../../tests/golden/scenes/image-100.json", import.meta.url),
          "utf8",
        ),
      ) as { steps: { command: { bytes?: string } }[] }
    ).steps[1]?.command.bytes ?? "",
    "base64",
  ),
];

async function open(page: Page): Promise<void> {
  await page.goto("/");
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
  await page.evaluate(async () => {
    await window.chromavelTestHooks?.dispatch({
      type: "NewDocument",
      name: "Assets",
      pageName: "Page 1",
      artboardName: "Artboard",
      artboardSize: [200, 200],
    });
  });
}

/** Imports `bytes`; the created node, or the error code it fails with. */
async function importImage(page: Page, bytes: number[]): Promise<string> {
  return page.evaluate(async (bytes) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) return "no test hooks";
    try {
      const outcome = await hooks.dispatch({
        type: "ImportImage",
        bytes: new Uint8Array(bytes),
        name: "pattern.png",
      });
      return `created ${String(outcome.created.length)}`;
    } catch (reason) {
      return (reason instanceof Error ? reason.message : String(reason)).split(":")[0] ?? "";
    }
  }, bytes);
}

test("t12 the OPFS asset store passes the conformance cases", async ({ page }) => {
  await page.goto("/");
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);
  expect(await page.evaluate(() => window.chromavelTestHooks?.assets.conformance())).toBeNull();
});

test("imports run in the job worker and store one asset per file", async ({ page }) => {
  await open(page);
  expect(await importImage(page, PNG)).toBe("created 1");
  expect(await importImage(page, PNG)).toBe("created 1");
  const hashes = await page.evaluate(() => window.chromavelTestHooks?.assets.list());
  expect(hashes).toHaveLength(1);
  const hash = hashes?.[0] ?? "";
  expect(await page.evaluate(() => window.chromavelTestHooks?.stores().LayerTree.length)).toBe(3);

  // The stored bytes decode to the working copy with its mip chain.
  expect(
    await page.evaluate((hash) => window.chromavelTestHooks?.assets.decode(hash, 8192), hash),
  ).toEqual({ type: "Decoded", width: 64, height: 64, levels: 7, bytes: 21844 });
  // A hash the store does not have.
  expect(
    await page.evaluate(() => window.chromavelTestHooks?.assets.decode("0".repeat(64), 8192)),
  ).toEqual({ type: "Failed", code: "asset.missing" });
});

test("a corrupt file fails with its code and changes nothing", async ({ page }) => {
  await open(page);
  expect(await importImage(page, PNG.slice(0, 60))).toBe("asset.decode_failed");
  expect(await importImage(page, [1, 2, 3, 4])).toBe("asset.unsupported_format");
  expect(await page.evaluate(() => window.chromavelTestHooks?.stores().LayerTree.length)).toBe(1);
  expect(await page.evaluate(() => window.chromavelTestHooks?.assets.list())).toEqual([]);
});
