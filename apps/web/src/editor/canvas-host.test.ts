// @vitest-environment jsdom
// The canvas host's link to the engine (SPEC-EDT-001 section 5, FR-9, FR-10, TR-4): the
// measured sizes, the theme's pasteboard color, the commands sent and the new design. The
// real canvas, worker and renderer are exercised end to end (T-8).
import type { Command, EngineClient } from "@chromavel/engine-client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { connectCanvas, measureCanvas, openNewDesign, parseCssColor } from "./canvas-host";

test("the device-pixel content box is used when it agrees with CSS size × ratio", () => {
  expect(
    measureCanvas({ width: 100.5, height: 50 }, 2, { inlineSize: 202, blockSize: 100 }),
  ).toEqual({ size: [100.5, 50], devicePixelRatio: 2, pixelSize: [202, 100] });
  // Reported in CSS pixels (Playwright's emulation): the product is used.
  expect(measureCanvas({ width: 100, height: 50 }, 2, { inlineSize: 100, blockSize: 50 })).toEqual({
    size: [100, 50],
    devicePixelRatio: 2,
    pixelSize: [200, 100],
  });
  expect(measureCanvas({ width: 33.3, height: 10 }, 1.5).pixelSize).toEqual([50, 15]);
});

test("computed colors become protocol colors; other forms are rejected", () => {
  expect(parseCssColor("rgb(233, 235, 239)")).toEqual([233 / 255, 235 / 255, 239 / 255, 1]);
  expect(parseCssColor("rgba(0, 0, 0, 0.5)")).toEqual([0, 0, 0, 0.5]);
  expect(parseCssColor("rgb(16 17 20 / 50%)")).toEqual([16 / 255, 17 / 255, 20 / 255, 0.5]);
  expect(parseCssColor("color(srgb 0.25 0.5 1 / 0.75)")).toEqual([0.25, 0.5, 1, 0.75]);
  expect(parseCssColor("Canvas")).toBeNull();
  expect(parseCssColor("rgb(300, 0, 0)")).toBeNull();
  expect(parseCssColor("oklch(0.5 0.1 200)")).toBeNull();
});

/** A media query list whose `change` listeners the test can call. */
interface FakeQuery {
  media: string;
  listeners: Set<() => void>;
}

let observers: ((entries: unknown[]) => void)[] = [];
let queries: FakeQuery[] = [];
let ratio = 1;

beforeEach(() => {
  observers = [];
  queries = [];
  ratio = 1;
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(callback: (entries: unknown[]) => void) {
        observers.push(callback);
      }
      observe() {
        return undefined;
      }
      disconnect() {
        return undefined;
      }
    },
  );
  vi.spyOn(window, "matchMedia").mockImplementation((media) => {
    const query: FakeQuery = { media, listeners: new Set() };
    queries.push(query);
    return {
      media,
      matches: false,
      addEventListener: (_type: string, listener: () => void) => query.listeners.add(listener),
      removeEventListener: (_type: string, listener: () => void) =>
        query.listeners.delete(listener),
    } as unknown as MediaQueryList;
  });
  vi.spyOn(window, "devicePixelRatio", "get").mockImplementation(() => ratio);
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => {
    callback(0);
    return 1;
  });
  HTMLCanvasElement.prototype.transferControlToOffscreen = function () {
    return { transferred: this } as unknown as OffscreenCanvas;
  };
  vi.spyOn(HTMLCanvasElement.prototype, "getBoundingClientRect").mockReturnValue({
    width: 300,
    height: 200,
  } as DOMRect);
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

function fakeClient() {
  const commands: Command[] = [];
  const attached: unknown[] = [];
  const client = {
    attachCanvas: (canvas: OffscreenCanvas) => {
      attached.push(canvas);
    },
    dispatch: (command: Command) => {
      commands.push(command);
      return Promise.resolve({ type: "CommandOutcome", created: [] });
    },
  } as unknown as Pick<EngineClient, "attachCanvas" | "dispatch">;
  return { client, commands, attached };
}

test("the canvas moves to the engine and its size, ratio and pasteboard follow", () => {
  const host = document.createElement("div");
  host.style.backgroundColor = "rgb(233, 235, 239)";
  document.body.append(host);
  const { client, commands, attached } = fakeClient();
  let themeListener: () => void = () => undefined;
  const stop = connectCanvas(host, client, {
    className: "canvas",
    onThemeChange: (listener) => {
      themeListener = listener;
      return () => undefined;
    },
  });

  const canvas = host.querySelector("canvas");
  expect(canvas?.getAttribute("aria-hidden")).toBe("true");
  expect(attached).toEqual([{ transferred: canvas }]);
  expect(commands).toEqual([
    { type: "SetPasteboard", color: [233 / 255, 235 / 255, 239 / 255, 1] },
  ]);

  // The first resize entry sends the size; the same size again sends nothing.
  observers[0]?.([{ devicePixelContentBoxSize: [{ inlineSize: 300, blockSize: 200 }] }]);
  observers[0]?.([{ devicePixelContentBoxSize: [{ inlineSize: 300, blockSize: 200 }] }]);
  expect(commands.slice(1)).toEqual([
    { type: "SetCanvasSize", size: [300, 200], devicePixelRatio: 1, pixelSize: [300, 200] },
  ]);

  // A pixel-ratio change without a resize entry (FR-10).
  ratio = 2;
  const ratioQuery = queries.find((query) => query.media === "(resolution: 1dppx)");
  for (const listener of ratioQuery?.listeners ?? []) listener();
  expect(commands.at(-1)).toEqual({
    type: "SetCanvasSize",
    size: [300, 200],
    devicePixelRatio: 2,
    pixelSize: [600, 400],
  });
  expect(queries.some((query) => query.media === "(resolution: 2dppx)")).toBe(true);

  // A theme change sends the new pasteboard; an unchanged one sends nothing.
  host.style.backgroundColor = "rgb(16, 17, 20)";
  themeListener();
  themeListener();
  expect(commands.filter((command) => command.type === "SetPasteboard")).toHaveLength(2);
  expect(commands.at(-1)).toEqual({
    type: "SetPasteboard",
    color: [16 / 255, 17 / 255, 20 / 255, 1],
  });

  stop();
  expect(host.querySelector("canvas")).toBeNull();
  host.remove();
});

test("the editor opens one new design per engine", () => {
  const { client, commands } = fakeClient();
  const names = { name: "Untitled design", pageName: "Page 1", artboardName: "Artboard" };
  openNewDesign(client, names);
  openNewDesign(client, names);
  expect(commands).toEqual([
    {
      type: "NewDocument",
      name: "Untitled design",
      pageName: "Page 1",
      artboardName: "Artboard",
      artboardSize: [1920, 1080],
    },
  ]);
});
