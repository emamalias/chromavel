// SPEC-ENG-003 T-3, browser part: the shared script of `crates/chromavel-engine/tests/script.json`,
// unchanged, through `EngineClient` and the engine worker of the test-hooks build. Commands and
// queries go through the client; the expected view-model states are compared with the client's
// stores right after each request settles, so they hold only if every patch was applied before
// the result (FR-4) and the patches add up to the engine's state. The format and the matching
// rules are those of `crates/chromavel-engine/tests/script/runner.rs`.
import { readFileSync } from "node:fs";

import { expect, type Page, test } from "./fixtures";

type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

interface Step {
  note?: string;
  command?: Json;
  query?: Json;
  error?: string;
  bind?: string[];
  /** Result members kept under a name, as `@name` (bytes as arrays). */
  keep?: Record<string, string>;
  result?: Json;
  expect?: Record<string, Json>;
}

const script = JSON.parse(
  readFileSync(
    new URL("../../../crates/chromavel-engine/tests/script.json", import.meta.url),
    "utf8",
  ),
) as { steps: Step[] };

type Outcome = { ok: true; value: Json } | { ok: false; code: string };

/**
 * Sends one request through the test hooks; an `EngineRequestError` becomes its code. The
 * body and the outcome cross into the page as JSON text.
 */
async function send(page: Page, kind: "command" | "query", body: Json): Promise<Outcome> {
  const text = await page.evaluate(
    async ([kind, body]) => {
      const hooks = window.chromavelTestHooks;
      if (hooks === undefined) throw new Error("no test hooks");
      try {
        // The script also sends messages this build does not know, so the body is not typed.
        // `bytes` travel as `Uint8Array` on the bridge and as arrays in the script.
        const message: unknown = JSON.parse(body, (key, item: unknown) =>
          key === "bytes" && Array.isArray(item) ? new Uint8Array(item as number[]) : item,
        );
        const value: unknown =
          kind === "command"
            ? await hooks.dispatch(message as Parameters<typeof hooks.dispatch>[0])
            : await hooks.query(message as Parameters<typeof hooks.query>[0]);
        return JSON.stringify({ ok: true, value }, (_key, item: unknown) =>
          item instanceof Uint8Array ? Array.from(item) : item,
        );
      } catch (reason) {
        const error = (reason as { error?: { code?: string } }).error;
        return JSON.stringify({ ok: false, code: error?.code ?? String(reason) });
      }
    },
    [kind, JSON.stringify(body)] as const,
  );
  return JSON.parse(text) as Outcome;
}

function substitute(value: Json, bindings: Map<string, Json>, label: string): Json {
  if (typeof value === "string" && value.startsWith("@")) {
    const id = bindings.get(value.slice(1));
    if (id === undefined) throw new Error(`${label}: ${value} is not bound`);
    return id;
  }
  if (Array.isArray(value)) return value.map((item) => substitute(item, bindings, label));
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value).map(([key, item]) => [key, substitute(item, bindings, label)]),
    );
  }
  return value;
}

/** Throws unless `actual` matches `pattern`. */
function check(pattern: Json, actual: Json | undefined, path: string): void {
  if (Array.isArray(pattern)) {
    // A trailing "..." matches any array that starts with the items before it.
    const prefix = pattern.at(-1) === "...";
    const items = prefix ? pattern.slice(0, -1) : pattern;
    if (
      !Array.isArray(actual) ||
      (prefix ? actual.length < items.length : actual.length !== items.length)
    ) {
      throw new Error(
        `${path}: expected ${JSON.stringify(pattern)}, got ${JSON.stringify(actual)}`,
      );
    }
    items.forEach((item, index) => {
      check(item, actual[index], `${path}[${String(index)}]`);
    });
  } else if (pattern !== null && typeof pattern === "object") {
    if (actual === null || typeof actual !== "object" || Array.isArray(actual)) {
      throw new Error(`${path}: expected an object, got ${JSON.stringify(actual)}`);
    }
    for (const [key, item] of Object.entries(pattern)) check(item, actual[key], `${path}.${key}`);
  } else if (pattern === null) {
    if (actual !== null && actual !== undefined) {
      throw new Error(`${path}: expected null, got ${JSON.stringify(actual)}`);
    }
  } else if (typeof pattern === "number" && typeof actual === "number") {
    if (Math.abs(pattern - actual) >= 1e-6) {
      throw new Error(`${path}: expected ${String(pattern)}, got ${String(actual)}`);
    }
  } else if (pattern !== actual) {
    throw new Error(`${path}: expected ${JSON.stringify(pattern)}, got ${JSON.stringify(actual)}`);
  }
}

test("t3 the shared script passes through EngineClient and the worker", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("status")).toHaveText(/^Engine .* ready$/);
  await page.waitForFunction(() => window.chromavelTestHooks !== undefined);

  const bindings = new Map<string, Json>();
  for (const [index, step] of script.steps.entries()) {
    const label = `step ${String(index + 1)} (${step.note ?? ""})`;
    const [kind, body] =
      step.command !== undefined
        ? (["command", step.command] as const)
        : (["query", step.query] as const);
    if (body === undefined) throw new Error(`${label}: needs a command or a query`);
    const outcome = await send(page, kind, substitute(body, bindings, label));
    if (step.error !== undefined) {
      expect(outcome, label).toEqual({ ok: false, code: step.error });
      continue;
    }
    if (!outcome.ok) throw new Error(`${label}: failed with ${outcome.code}`);
    const value = outcome.value as { created?: string[] } & Json;
    if (step.bind !== undefined) {
      const created = (value as { created?: string[] }).created ?? [];
      expect(created, label).toHaveLength(step.bind.length);
      step.bind.forEach((name, position) => {
        expect(bindings.has(name), `${label}: ${name} is bound twice`).toBe(false);
        bindings.set(name, created[position] ?? "");
      });
    }
    for (const [name, member] of Object.entries(step.keep ?? {})) {
      const kept = (value as Record<string, Json>)[member];
      expect(kept, `${label}: no \`${member}\``).toBeDefined();
      expect(bindings.has(name), `${label}: ${name} is bound twice`).toBe(false);
      bindings.set(name, kept ?? null);
    }
    if (step.result !== undefined)
      check(substitute(step.result, bindings, label), value, `${label}: result`);
    if (step.expect !== undefined) {
      const stores = JSON.parse(
        await page.evaluate(() => JSON.stringify(window.chromavelTestHooks?.stores() ?? null)),
      ) as Json;
      for (const [model, pattern] of Object.entries(step.expect)) {
        const state = (stores as Record<string, Json>)[model];
        check(substitute(pattern, bindings, label), state, `${label}: ${model}`);
      }
    }
  }
});
