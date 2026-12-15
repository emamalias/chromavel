// WebAssembly size report (T-0020; SPEC-ENG-003 TR-8). Prints the raw and the
// Brotli-compressed size of a binary; NFR-10 budgets the compressed size, which
// `size-budget.ts` enforces (T-0024).
//
// Usage: node tools/src/wasm-size.ts <file.wasm>

import { readFileSync } from "node:fs";
import { argv, exit } from "node:process";
import { brotliCompressSync, constants } from "node:zlib";

/** Size in bytes after Brotli at the highest quality, as a static host would serve it. */
export function brotliSize(bytes: Uint8Array): number {
  return brotliCompressSync(bytes, {
    params: {
      [constants.BROTLI_PARAM_QUALITY]: constants.BROTLI_MAX_QUALITY,
      [constants.BROTLI_PARAM_SIZE_HINT]: bytes.length,
    },
  }).length;
}

/** Formats a byte count in kibibytes with one decimal, for example `1234.5 KiB`. */
export function formatKiB(bytes: number): string {
  return `${(bytes / 1024).toFixed(1)} KiB`;
}

/** One report line: `<name>: <raw> raw, <brotli> Brotli`. */
export function sizeReport(name: string, bytes: Uint8Array): string {
  return `${name}: ${formatKiB(bytes.length)} raw, ${formatKiB(brotliSize(bytes))} Brotli`;
}

if (import.meta.main) {
  const file = argv[2];
  if (file === undefined) {
    console.error("Usage: node tools/src/wasm-size.ts <file.wasm>");
    exit(2);
  }
  console.log(sizeReport(file, readFileSync(file)));
}
