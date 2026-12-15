// Tests for the size budgets (T-0024; SPEC-ENG-003 T-13).
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { expect, test } from "vitest";

import {
  budgetFromNfr,
  formatDelta,
  formatKB,
  markdownReport,
  measure,
  type Measurement,
  parseBaseline,
} from "./size-budget.ts";
import { brotliSize } from "./wasm-size.ts";

const nfr = [
  "| ID | Requirement | Target | From |",
  "| --- | --- | --- | --- |",
  "| NFR-10 | Engine WebAssembly binary, compressed with Brotli | ≤ 3 MB; investigate if exceeded | MVP |",
  "| NFR-11 | Application JavaScript and CSS for the editor route, compressed | ≤ 350 kB | MVP |",
].join("\n");

const wasmBudget: Measurement = {
  id: "NFR-10",
  label: "Engine WebAssembly",
  bytes: 42_000,
  budget: 3_000_000,
};
const appBudget: Measurement = {
  id: "NFR-11",
  label: "Application JavaScript and CSS",
  bytes: 351_000,
  budget: 350_000,
};

test("t13 budgets are read from the NFR document in decimal units", () => {
  expect(budgetFromNfr(nfr, "NFR-10")).toBe(3_000_000);
  expect(budgetFromNfr(nfr, "NFR-11")).toBe(350_000);
});

test("t13 the real NFR document has both budgets", () => {
  const real = readFileSync(
    new URL("../../docs/product/non-functional-requirements.md", import.meta.url),
    "utf8",
  );
  expect(budgetFromNfr(real, "NFR-10")).toBe(3_000_000);
  expect(budgetFromNfr(real, "NFR-11")).toBe(350_000);
});

test("a missing requirement or target is an error, not a zero budget", () => {
  expect(() => budgetFromNfr(nfr, "NFR-99")).toThrow("NFR-99 not found");
  expect(() => budgetFromNfr("| NFR-10 | x | fast | MVP |", "NFR-10")).toThrow("no");
});

test("sizes and changes are formatted in kilobytes", () => {
  expect(formatKB(41_984)).toBe("42.0 kB");
  expect(formatDelta(1500, undefined)).toBe("no baseline");
  expect(formatDelta(1000, 1000)).toBe("unchanged");
  expect(formatDelta(1200, 1000)).toBe("+0.2 kB (+20.0%)");
  expect(formatDelta(900, 1000)).toBe("−0.1 kB (−10.0%)");
});

test("t13 measure sums the Brotli size of the files each budget counts", () => {
  const dist = mkdtempSync(join(tmpdir(), "size-budget-"));
  mkdirSync(join(dist, "assets"));
  const wasm = new Uint8Array(4096).fill(1);
  const js = new TextEncoder().encode("console.log('a');".repeat(50));
  const css = new TextEncoder().encode("body{margin:0}");
  writeFileSync(join(dist, "assets", "engine.wasm"), wasm);
  writeFileSync(join(dist, "assets", "index.js"), js);
  writeFileSync(join(dist, "assets", "index.css"), css);
  writeFileSync(join(dist, "index.html"), "<!doctype html>");

  expect(measure(dist, nfr)).toEqual([
    { ...wasmBudget, bytes: brotliSize(wasm) },
    { ...appBudget, bytes: brotliSize(js) + brotliSize(css) },
  ]);
});

test("t13 the report marks a size over its budget and shows the change against main", () => {
  const report = markdownReport([wasmBudget, appBudget], [{ ...wasmBudget, bytes: 40_000 }]);
  expect(report).toContain(
    "| NFR-10 | Engine WebAssembly | 42.0 kB | 3000.0 kB | +2.0 kB (+5.0%) | within budget |",
  );
  expect(report).toContain("| 351.0 kB | 350.0 kB | no baseline | **over budget** |");
});

test("a baseline that is not a list of measurements is ignored", () => {
  expect(parseBaseline('[{"id":"NFR-10","label":"x","bytes":1,"budget":2}]')).toHaveLength(1);
  expect(parseBaseline('{"id":"NFR-10"}')).toBeUndefined();
  expect(parseBaseline('[{"id":"NFR-10"}]')).toBeUndefined();
});
