// Runs the WebAssembly build of the OQ-02 rasterizer benchmark (T-0048) in Node and
// prints the same tables as the native runner. Usage: node raster_bench_wasm.mjs <module.wasm>
import { readFileSync } from "node:fs";

const names = ["tiny-skia", "vello_cpu"];
const scenarios = [
  "fill, 500 shapes at 1×",
  "stroke, 500 shapes at 1×",
  "fill + stroke, 500 shapes at 2× (re-raster after zoom)",
  "one 2,048 px ellipse, fill + stroke",
  "500 shapes at 1×, 8 px each (icons)",
];
const cases = ["circle r = 10.3", "circle r = 2.7", "star, 5 points"];

// `wgpu`'s unused bindings leave imports behind; they are never called.
const module = new WebAssembly.Module(readFileSync(process.argv[2]));
const imports = {};
for (const { module: from, name } of WebAssembly.Module.imports(module)) {
  imports[from] ??= {};
  imports[from][name] = () => {
    throw new Error(`${from}.${name} called`);
  };
}
imports.env.now = () => performance.now();
const instance = new WebAssembly.Instance(module, imports);
const { bench, quality } = instance.exports;

console.log(`| Scenario | ${names.join(" | ")} |`);
console.log(`| --- |${" ---: |".repeat(names.length)}`);
scenarios.forEach((name, s) => {
  const cells = names.map((_, c) => `${bench(c, s, 20).toFixed(2)} ms`);
  console.log(`| ${name} | ${cells.join(" | ")} |`);
});
console.log();
console.log(`| Quality (mean / max alpha error, area error) | ${names.join(" | ")} |`);
console.log(`| --- |${" --- |".repeat(names.length)}`);
cases.forEach((name, q) => {
  const cells = names.map(
    (_, c) =>
      `${quality(c, q, 0).toFixed(2)} / ${quality(c, q, 1).toFixed(0)}, ${(quality(c, q, 2) * 100 >= 0 ? "+" : "") + (quality(c, q, 2) * 100).toFixed(2)}%`,
  );
  console.log(`| ${name} | ${cells.join(" | ")} |`);
});
