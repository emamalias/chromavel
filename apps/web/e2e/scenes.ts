// The golden scenes' scripts replayed in the editor's session of the test-hooks build, and
// its frames read back (SPEC-RND-001 T-13, SPEC-EXP-001 T-1): shared by the compositor's
// and the export's browser tests.
import { readFile } from "node:fs/promises";

import type { CaptureRequest } from "@chromavel/engine-client";

import type { Page } from "./fixtures";

export const GOLDEN = new URL("../../../tests/golden/", import.meta.url);
/** The pasteboard of the references: the renderer's default, not the theme's. */
const PASTEBOARD = [0xe5 / 255, 0xe5 / 255, 0xe5 / 255, 1];

/** A read-back image as it crosses from the page: premultiplied RGBA8. */
export interface Image {
  width: number;
  height: number;
  rgba: number[];
}

export interface View {
  origin: [number, number];
  zoom: number;
}

/**
 * Replays the scene script `scene` in the live session: each command is dispatched, `bind`
 * names its created IDs, `"@name"` and `"@page"` stand for them, and an `ImportImage`'s
 * base64 bytes are decoded. Returns the scene's view.
 */
export async function replay(page: Page, scene: string): Promise<View> {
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

export async function capture(page: Page, request: CaptureRequest): Promise<Image> {
  return page.evaluate(async (drawn) => {
    const hooks = window.chromavelTestHooks;
    if (hooks === undefined) throw new Error("no test hooks");
    const { width, height, rgba } = await hooks.capture(drawn);
    return { width, height, rgba: Array.from(rgba) };
  }, request);
}
