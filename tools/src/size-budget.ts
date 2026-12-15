// Size budgets (T-0024; SPEC-ENG-003 T-13; performance-guidelines.md, "Regression
// tracking"). Measures the Brotli-compressed size of a production build of apps/web
// against the budgets in non-functional-requirements.md: NFR-10 (the engine's
// WebAssembly) and NFR-11 (application JavaScript and CSS). The budgets are read from
// that document, so changing one is a reviewed change to the NFR, not to CI.
// With a baseline (the report of the last build of main), each size gets its change.
//
// Usage: node tools/src/size-budget.ts <dist> --out <dir> [--baseline <report.json>]
// Writes <dir>/report.json and <dir>/report.md; exits 1 if a budget is exceeded.

import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { extname, join } from "node:path";
import { argv, exit } from "node:process";
import { parseArgs } from "node:util";

import { brotliSize } from "./wasm-size.ts";

export interface Budget {
  /** Requirement ID, for example `NFR-10`. */
  id: string;
  /** What is measured. */
  label: string;
  /** File extensions under `assets/` that count towards it. */
  extensions: readonly string[];
}

export const BUDGETS: readonly Budget[] = [
  { id: "NFR-10", label: "Engine WebAssembly", extensions: [".wasm"] },
  { id: "NFR-11", label: "Application JavaScript and CSS", extensions: [".js", ".css"] },
];

export interface Measurement {
  id: string;
  label: string;
  /** Brotli-compressed bytes. */
  bytes: number;
  /** Budget in bytes. */
  budget: number;
}

const UNITS: Readonly<Record<string, number>> = { kB: 1000, MB: 1000 * 1000 };

/** The `≤ <n> kB|MB` target of requirement `id` in the NFR document, in bytes. */
export function budgetFromNfr(nfr: string, id: string): number {
  const row = nfr.split("\n").find((line) => line.startsWith(`| ${id} |`));
  if (row === undefined) throw new Error(`${id} not found in the NFR document`);
  const target = /≤ (\d+(?:\.\d+)?) (kB|MB)\b/.exec(row);
  const amount = target?.[1];
  const unit = target?.[2];
  if (amount === undefined || unit === undefined) {
    throw new Error(`${id} has no "≤ <n> kB" or "≤ <n> MB" target`);
  }
  return Math.round(Number(amount) * (UNITS[unit] ?? 1));
}

/** Formats bytes in kilobytes (1000 bytes, as the NFRs use) with one decimal. */
export function formatKB(bytes: number): string {
  return `${(bytes / 1000).toFixed(1)} kB`;
}

/** The change from `before` to `after`, for example `+1.2 kB (+3.0%)`. */
export function formatDelta(after: number, before: number | undefined): string {
  if (before === undefined) return "no baseline";
  const delta = after - before;
  if (delta === 0) return "unchanged";
  const sign = delta > 0 ? "+" : "−";
  const percent = before === 0 ? "" : ` (${sign}${((Math.abs(delta) / before) * 100).toFixed(1)}%)`;
  return `${sign}${formatKB(Math.abs(delta))}${percent}`;
}

/** Measures the files of `dist/assets` that each budget counts. */
export function measure(dist: string, nfr: string): Measurement[] {
  const assets = join(dist, "assets");
  const files = readdirSync(assets);
  return BUDGETS.map(({ id, label, extensions }) => ({
    id,
    label,
    bytes: files
      .filter((file) => extensions.includes(extname(file)))
      .reduce((sum, file) => sum + brotliSize(readFileSync(join(assets, file))), 0),
    budget: budgetFromNfr(nfr, id),
  }));
}

/** A Markdown table of the measurements, with changes against `baseline` if given. */
export function markdownReport(
  measurements: readonly Measurement[],
  baseline: readonly Measurement[] | undefined,
): string {
  const rows = measurements.map((m) => {
    const before = baseline?.find((b) => b.id === m.id)?.bytes;
    const status = m.bytes <= m.budget ? "within budget" : "**over budget**";
    return `| ${m.id} | ${m.label} | ${formatKB(m.bytes)} | ${formatKB(m.budget)} | ${formatDelta(m.bytes, before)} | ${status} |`;
  });
  return [
    "### Size budgets",
    "",
    "Brotli-compressed sizes of the production build of `apps/web`; budgets from `docs/product/non-functional-requirements.md`.",
    "",
    "| Budget | Measures | Size | Budget | Change against main | Status |",
    "| --- | --- | --- | --- | --- | --- |",
    ...rows,
    "",
  ].join("\n");
}

/** Parses a baseline report; anything that is not an array of measurements is ignored. */
export function parseBaseline(json: string): Measurement[] | undefined {
  const value: unknown = JSON.parse(json);
  if (!Array.isArray(value)) return undefined;
  const measurements = value.filter(
    (item): item is Measurement =>
      typeof item === "object" &&
      item !== null &&
      typeof (item as Record<string, unknown>).id === "string" &&
      typeof (item as Record<string, unknown>).bytes === "number",
  );
  return measurements.length === value.length ? measurements : undefined;
}

if (import.meta.main) {
  const { values, positionals } = parseArgs({
    args: argv.slice(2),
    allowPositionals: true,
    options: { out: { type: "string" }, baseline: { type: "string" } },
  });
  const dist = positionals[0];
  if (dist === undefined || values.out === undefined) {
    console.error(
      "Usage: node tools/src/size-budget.ts <dist> --out <dir> [--baseline <report.json>]",
    );
    exit(2);
  }
  const nfr = readFileSync("docs/product/non-functional-requirements.md", "utf8");
  const measurements = measure(dist, nfr);
  const baseline =
    values.baseline !== undefined && existsSync(values.baseline)
      ? parseBaseline(readFileSync(values.baseline, "utf8"))
      : undefined;
  const report = markdownReport(measurements, baseline);
  mkdirSync(values.out, { recursive: true });
  writeFileSync(join(values.out, "report.json"), `${JSON.stringify(measurements, null, 2)}\n`);
  writeFileSync(join(values.out, "report.md"), report);
  console.log(report);
  const over = measurements.filter((m) => m.bytes > m.budget);
  if (over.length > 0) {
    console.error(`Over budget: ${over.map((m) => m.id).join(", ")}`);
    exit(1);
  }
}
