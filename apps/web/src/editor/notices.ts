// The engine's notices shown to the user (SPEC-EDT-009 FR-71 – FR-73): every `Notice` a
// feature does not show itself becomes a toast, once per 10 s for the same code and
// parameters, warnings and errors until closed; the canvas cannot draw after `gpu.*`
// errors; and the counts of missing images and fonts when they grow.

import type { EngineClient, EngineError } from "@chromavel/engine-client";
import { TOAST_TIMEOUT_MS, toastQueue } from "@chromavel/ui";

import { errorMessage, t } from "../i18n/messages";

/** The same notice is shown once in this time (FR-71). */
export const REPEAT_MS = 10_000;

/** Notices a feature shows itself (FR-71): the downscale toast of SPEC-EDT-004 FR-24 and
 * the load report of FR-24; the paste messages of SPEC-EDT-008 are the `clipboard.*`
 * codes. */
const SHOWN_ELSEWHERE = new Set(["asset.downscaled", "format.load_report"]);

/** Whether `notice` means the canvas cannot draw (FR-72): no renderer, a render error, or a
 * device loss that was not recovered. A loss reported as a warning was recovered
 * (SPEC-RND-001 FR-11) and is not shown. */
export function canvasFailure(notice: EngineError): boolean {
  return notice.code.startsWith("gpu.") && notice.severity === "error";
}

function shownElsewhere(notice: EngineError): boolean {
  return (
    SHOWN_ELSEWHERE.has(notice.code) ||
    notice.code.startsWith("clipboard.") ||
    notice.code.startsWith("gpu.")
  );
}

export interface NoticeOptions {
  /** The canvas cannot draw (FR-72). */
  onCanvasFailure: (notice: EngineError) => void;
  /** The clock, in ms; `performance.now` by default. */
  now?: () => number;
  /** Shows a toast that closes after `timeout` ms, or stays until closed; the toast
   * region's queue by default. */
  show?: (title: string, timeout: number | undefined) => void;
}

function showToast(title: string, timeout: number | undefined) {
  toastQueue.add({ title }, timeout === undefined ? {} : { timeout });
}

export type NoticeSource = Pick<EngineClient, "on"> & {
  viewModels: Pick<EngineClient["viewModels"], "documentInfo">;
};

/** Shows `client`'s notices; returns the function that stops. */
export function connectNotices(client: NoticeSource, options: NoticeOptions): () => void {
  const now = options.now ?? (() => performance.now());
  const show = options.show ?? showToast;
  const shown = new Map<string, number>();
  const stopNotices = client.on("Notice", ({ notice }) => {
    if (canvasFailure(notice)) options.onCanvasFailure(notice);
    if (shownElsewhere(notice)) return;
    const key = JSON.stringify([notice.code, notice.params ?? {}]);
    const time = now();
    const last = shown.get(key);
    if (last !== undefined && time - last < REPEAT_MS) return;
    shown.set(key, time);
    show(errorMessage(notice), notice.severity === "info" ? TOAST_TIMEOUT_MS : undefined);
  });

  // FR-73: the counts, when a list becomes non-empty or gains entries, per document.
  let document: string | null = null;
  let assets = new Set<string>();
  let fonts = new Set<string>();
  const stopInfo = client.viewModels.documentInfo.subscribe(({ state }) => {
    if (state === null) return;
    if (state.id !== document) {
      document = state.id;
      assets = new Set();
      fonts = new Set();
    }
    const grew = (seen: Set<string>, current: string[]) =>
      current.some((entry) => !seen.has(entry));
    const lines: string[] = [];
    if (grew(assets, state.missingAssets)) {
      lines.push(t("notice.missingImages", { count: state.missingAssets.length }));
    }
    if (grew(fonts, state.missingFonts)) {
      lines.push(t("notice.missingFonts", { count: state.missingFonts.length }));
    }
    assets = new Set(state.missingAssets);
    fonts = new Set(state.missingFonts);
    if (lines.length > 0) show(`${lines.join(". ")}.`, undefined);
  });
  return () => {
    stopNotices();
    stopInfo();
  };
}
