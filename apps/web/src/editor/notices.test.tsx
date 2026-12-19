// @vitest-environment jsdom
// SPEC-EDT-009 T-18, notices: a `Notice` becomes a toast with its message, once per 10 s
// for the same code and parameters; warnings stay, information closes; notices a feature
// shows itself are not repeated; the canvas message for `gpu.unavailable` and `gpu.error`
// (not for a recovered device loss); the counts of FR-73 when `missingAssets` and
// `missingFonts` grow.

import type { DocumentInfo, EngineError } from "@chromavel/engine-client";
import { TOAST_TIMEOUT_MS } from "@chromavel/ui";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";
import { createStore } from "zustand/vanilla";

import { errorMessage } from "../i18n/messages";
import { CanvasFailed } from "./CanvasHost";
import { connectNotices, type NoticeSource, REPEAT_MS } from "./notices";

function fakeClient() {
  const listeners = new Set<(event: { notice: EngineError }) => void>();
  const documentInfo = createStore<{ state: DocumentInfo | null }>(() => ({ state: null }));
  const source = {
    on: (_type: string, listener: (event: { notice: EngineError }) => void) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    viewModels: { documentInfo },
  } as unknown as NoticeSource;
  return {
    source,
    notice: (notice: EngineError) => {
      for (const listener of listeners) listener({ notice });
    },
    info: (id: string, missingAssets: string[], missingFonts: string[]) => {
      documentInfo.setState({
        state: { id, missingAssets, missingFonts } as unknown as DocumentInfo,
      });
    },
  };
}

function connect() {
  const client = fakeClient();
  let time = 0;
  const show = vi.fn<(title: string, timeout: number | undefined) => void>();
  const onCanvasFailure = vi.fn();
  const stop = connectNotices(client.source, { now: () => time, show, onCanvasFailure });
  return {
    client,
    show,
    onCanvasFailure,
    stop,
    advance: (ms: number) => {
      time += ms;
    },
  };
}

const FONT: EngineError = {
  code: "font.unavailable",
  severity: "warning",
  params: { file: "Inter.ttf" },
};

test("a notice is a toast with its message, once per 10 s for the same code and parameters", () => {
  const { client, show, advance } = connect();
  client.notice(FONT);
  expect(show).toHaveBeenLastCalledWith(errorMessage(FONT), undefined);
  advance(REPEAT_MS - 1);
  client.notice(FONT);
  expect(show).toHaveBeenCalledTimes(1);
  // Other parameters are another notice.
  client.notice({ ...FONT, params: { file: "Lora.ttf" } });
  expect(show).toHaveBeenCalledTimes(2);
  advance(1);
  client.notice(FONT);
  expect(show).toHaveBeenCalledTimes(3);
});

test("warnings and errors stay until closed; information closes by itself", () => {
  const { client, show } = connect();
  client.notice({ code: "asset.decode_failed", severity: "error" });
  expect(show).toHaveBeenLastCalledWith(
    "An image could not be read; it may be damaged.",
    undefined,
  );
  client.notice({ code: "asset.cmyk_converted", severity: "info" });
  expect(show).toHaveBeenLastCalledWith("The CMYK image was converted to RGB.", TOAST_TIMEOUT_MS);
});

test("notices a feature shows itself are not shown twice", () => {
  const { client, show } = connect();
  client.notice({ code: "asset.downscaled", severity: "info" });
  client.notice({ code: "format.load_report", severity: "info" });
  client.notice({ code: "clipboard.assets_missing", severity: "warning", params: { count: 1 } });
  expect(show).not.toHaveBeenCalled();
});

test("the canvas message for gpu.unavailable and gpu.error, not for a recovered loss", async () => {
  const { client, show, onCanvasFailure } = connect();
  client.notice({ code: "gpu.device_lost", severity: "warning" });
  expect(onCanvasFailure).not.toHaveBeenCalled();
  client.notice({ code: "gpu.unavailable", severity: "error" });
  client.notice({ code: "gpu.error", severity: "error" });
  client.notice({ code: "gpu.device_lost", severity: "error" });
  expect(onCanvasFailure).toHaveBeenCalledTimes(3);
  expect(show).not.toHaveBeenCalled();

  const reload = vi.fn();
  render(<CanvasFailed reload={reload} />);
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toContain("The canvas can't be drawn");
  expect(alert.textContent).toContain("hardware acceleration");
  await userEvent.setup().click(screen.getByRole("button", { name: "Reload" }));
  expect(reload).toHaveBeenCalledOnce();
});

test("the counts of missing images and fonts when the lists grow", () => {
  const { client, show, stop } = connect();
  client.info("d1", [], []);
  expect(show).not.toHaveBeenCalled();
  client.info("d1", ["a"], []);
  expect(show).toHaveBeenLastCalledWith("1 image is missing from this browser.", undefined);
  client.info("d1", ["a"], []);
  expect(show).toHaveBeenCalledTimes(1);
  client.info("d1", ["a", "b"], ["Lora"]);
  expect(show).toHaveBeenLastCalledWith(
    "2 images are missing from this browser. 1 font is not available; another font is shown.",
    undefined,
  );
  // Fewer is not news; another document starts over.
  client.info("d1", ["b"], ["Lora"]);
  expect(show).toHaveBeenCalledTimes(2);
  client.info("d2", ["b"], []);
  expect(show).toHaveBeenCalledTimes(3);
  stop();
  client.info("d2", ["b", "c"], []);
  client.notice(FONT);
  expect(show).toHaveBeenCalledTimes(3);
});
