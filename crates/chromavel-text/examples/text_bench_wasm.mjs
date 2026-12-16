// Runs the WebAssembly build of the OQ-03 text-stack benchmark (T-0050) in Node and
// prints the timing table and the corpus hashes, to compare with the native runner.
// Usage: node text_bench_wasm.mjs <module.wasm> <font directory>
import { readFileSync } from "node:fs";
import { join } from "node:path";

const candidates = ["parley", "cosmic-text"];
const scenarios = [
  "5,000 Latin characters, wrapped at 600",
  "5,000 mixed-script characters, wrapped at 600",
  "5,000 Latin characters, auto-width",
  "corpus, all samples",
];
const files = [
  "Inter[opsz,wght].ttf",
  "NotoSansArabic[wdth,wght].ttf",
  "NotoSansHebrew[wdth,wght].ttf",
  "NotoSansDevanagari[wdth,wght].ttf",
  "NotoSansSC-Regular.otf",
  "NotoEmoji[wght].ttf",
];
const samples = 9;

const module = new WebAssembly.Module(readFileSync(process.argv[2]));
const imports = {};
for (const { module: from, name } of WebAssembly.Module.imports(module)) {
  imports[from] ??= {};
  imports[from][name] = () => {
    throw new Error(`${from}.${name} called`);
  };
}
imports.env.now = () => performance.now();
const { exports } = new WebAssembly.Instance(module, imports);
files.forEach((file, index) => {
  const bytes = readFileSync(join(process.argv[3], file));
  const ptr = exports.alloc(bytes.length);
  new Uint8Array(exports.memory.buffer, ptr, bytes.length).set(bytes);
  exports.add_font(ptr, bytes.length, index);
});

console.log(`| Scenario (median ms) | ${candidates.join(" | ")} |`);
console.log(`| --- |${" ---: |".repeat(candidates.length)}`);
scenarios.forEach((name, s) => {
  const cells = candidates.map((_, c) => exports.bench(c, s, 20).toFixed(2));
  console.log(`| ${name} | ${cells.join(" | ")} |`);
});
console.log();
for (let c = 0; c < candidates.length; c++) {
  const hashes = [];
  for (let s = 0; s < samples; s++) {
    hashes.push(BigInt.asUintN(64, exports.hash(c, s)).toString(16).padStart(16, "0"));
  }
  console.log(`${candidates[c]} hashes: ${hashes.join(" ")}`);
}
