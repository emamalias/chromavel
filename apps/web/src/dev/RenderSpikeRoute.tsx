// Development route of the rendering spike (M1.4, `/dev/render-spike`): renders the
// test scene in the spike worker and shows the backend, formats, frame timing and
// device-loss recoveries. `?backend=webgpu|webgl2` forces a backend and
// `?intermediate=unorm8` the 8-bit intermediate target. Exists only in development
// and test-hooks builds. The unsupported-device screen of the shell arrives with M1.5.

import "./render-spike-hooks";

import {
  type FromSpike,
  RenderSpikeClient,
  type RenderSpikeError,
  type RenderSpikeInfo,
  type SpikeBackend,
  type SpikeIntermediate,
  type SpikeSize,
  type SpikeStats,
} from "@chromavel/engine-client";
import { useEffect, useReducer, useRef } from "react";

import { activeLocale } from "../i18n/catalog";
import { errorMessage } from "../i18n/messages";
import { type DevMessageId, t } from "./messages";
import styles from "./RenderSpikeRoute.module.css";

interface View {
  status: "starting" | "running" | "recovering" | "failed";
  info?: RenderSpikeInfo;
  firstFrameMs?: number;
  stats?: SpikeStats;
  losses: number;
  recoveries: number;
  lastRecoveryMs?: number;
  error?: RenderSpikeError;
}

function reduce(view: View, message: FromSpike): View {
  switch (message.kind) {
    case "started":
      return { ...view, status: "running", info: message.info, firstFrameMs: message.firstFrameMs };
    case "stats":
      return { ...view, stats: message.stats };
    case "device_lost":
      return { ...view, status: "recovering", losses: view.losses + 1 };
    case "recovered":
      return {
        ...view,
        status: "running",
        info: message.info,
        recoveries: view.recoveries + 1,
        lastRecoveryMs: message.recoveryMs,
      };
    case "failed":
      return { ...view, status: "failed", error: message.error };
    case "frame":
    case "frame_failed":
      return view;
  }
}

function option<T extends string>(name: string, allowed: readonly T[], fallback: T): T {
  const value = new URLSearchParams(location.search).get(name);
  return allowed.find((candidate) => candidate === value) ?? fallback;
}

/**
 * The canvas size in device pixels. `devicePixelContentBoxSize` is exact (it accounts
 * for pixel snapping) but Safari lacks it, and Playwright's device-scale emulation
 * reports it in CSS pixels; when it disagrees with the CSS size times the ratio by more
 * than snapping can explain, the product is used instead.
 */
function measure(canvas: HTMLCanvasElement, entry?: ResizeObserverEntry): SpikeSize {
  const devicePixelRatio = window.devicePixelRatio;
  const rect = canvas.getBoundingClientRect();
  const widthPx = Math.round(rect.width * devicePixelRatio);
  const heightPx = Math.round(rect.height * devicePixelRatio);
  const box =
    entry !== undefined && "devicePixelContentBoxSize" in entry
      ? entry.devicePixelContentBoxSize[0]
      : undefined;
  if (
    box !== undefined &&
    Math.abs(box.inlineSize - widthPx) <= SNAPPING_TOLERANCE_PX &&
    Math.abs(box.blockSize - heightPx) <= SNAPPING_TOLERANCE_PX
  ) {
    return { widthPx: box.inlineSize, heightPx: box.blockSize, devicePixelRatio };
  }
  return { widthPx, heightPx, devicePixelRatio };
}

/** How far pixel snapping can move a device-pixel edge from CSS size × ratio. */
const SNAPPING_TOLERANCE_PX = 2;

export function RenderSpikeRoute() {
  const stage = useRef<HTMLDivElement>(null);
  const client = useRef<RenderSpikeClient | null>(null);
  const [view, dispatch] = useReducer(reduce, { status: "starting", losses: 0, recoveries: 0 });

  useEffect(() => {
    const container = stage.current;
    if (container === null) return;
    // A canvas can be transferred to a worker once, so each effect run gets a new one.
    const canvas = document.createElement("canvas");
    canvas.setAttribute("role", "img");
    canvas.setAttribute("aria-label", t("spike.canvas"));
    container.append(canvas);

    const backend = option<SpikeBackend>("backend", ["auto", "webgpu", "webgl2"], "auto");
    const intermediate = option<SpikeIntermediate>("intermediate", ["auto", "unorm8"], "auto");
    performance.mark("spike:start");
    const spike = RenderSpikeClient.start(canvas, measure(canvas), { backend, intermediate });
    client.current = spike;
    const unsubscribe = spike.onMessage((message) => {
      if (message.kind === "started") performance.measure("spike:first-frame", "spike:start");
      dispatch(message);
    });
    const observer = new ResizeObserver(([entry]) => {
      spike.resize(measure(canvas, entry));
    });
    try {
      observer.observe(canvas, { box: "device-pixel-content-box" });
    } catch {
      observer.observe(canvas);
    }
    window.chromavelRenderSpike = {
      readFrame: async (timeSeconds, widthPx, heightPx) =>
        Array.from(await spike.readFrame(timeSeconds, widthPx, heightPx)),
      loseDevice: () => {
        spike.loseDevice();
      },
    };

    return () => {
      delete window.chromavelRenderSpike;
      observer.disconnect();
      unsubscribe();
      spike.terminate();
      client.current = null;
      canvas.remove();
    };
  }, []);

  const unsupported = view.status === "failed" && view.error?.code === "gpu.unavailable";
  return (
    <>
      <h2>{t("spike.title")}</h2>
      <nav aria-label={t("spike.options")}>
        <ul className={styles.options}>
          <li>
            <a href="?backend=auto">{t("spike.backend.auto")}</a>
          </li>
          <li>
            <a href="?backend=webgpu">{t("spike.backend.webgpu")}</a>
          </li>
          <li>
            <a href="?backend=webgl2">{t("spike.backend.webgl2")}</a>
          </li>
          <li>
            <a href="?intermediate=unorm8">{t("spike.intermediate.unorm8")}</a>
          </li>
        </ul>
      </nav>
      {view.status === "failed" && view.error !== undefined && (
        <section role="alert" aria-labelledby="spike-failed-title">
          <h3 id="spike-failed-title">
            {unsupported
              ? t("spike.unsupported.title")
              : errorMessage({ code: view.error.code, severity: "error" })}
          </h3>
          {unsupported && <p>{t("spike.unsupported.body")}</p>}
          <details>
            <summary>{t("spike.details")}</summary>
            <pre data-testid="spike-failure-detail">{view.error.debug}</pre>
          </details>
        </section>
      )}
      <div className={styles.stage} ref={stage} hidden={unsupported} />
      <p role="status" data-testid="spike-status">
        {t(statusMessage[view.status])}
      </p>
      {view.info !== undefined && <Facts view={view} info={view.info} />}
      <button
        type="button"
        disabled={view.status !== "running"}
        onClick={() => client.current?.loseDevice()}
      >
        {t("spike.loseDevice")}
      </button>
    </>
  );
}

const statusMessage: Record<View["status"], DevMessageId> = {
  starting: "spike.status.starting",
  running: "spike.status.running",
  recovering: "spike.status.recovering",
  failed: "spike.status.failed",
};

function Facts({ view, info }: { view: View; info: RenderSpikeInfo }) {
  const number = new Intl.NumberFormat(activeLocale(), { maximumFractionDigits: 1 });
  const ms = (value: number | undefined) =>
    value === undefined ? "–" : t("spike.ms", { value: number.format(value) });
  const rows: [DevMessageId, string][] = [
    ["spike.fact.backend", info.backend],
    ["spike.fact.adapter", info.adapter || "–"],
    ["spike.fact.surfaceFormat", info.surfaceFormat],
    ["spike.fact.intermediateFormat", info.intermediateFormat],
    ["spike.fact.float16", t(info.float16Renderable ? "spike.yes" : "spike.no")],
    ["spike.fact.maxTexture", number.format(info.maxTextureDimension2d)],
    [
      "spike.fact.canvasSize",
      view.stats === undefined
        ? "–"
        : t("spike.canvasSize", {
            width: view.stats.size.widthPx,
            height: view.stats.size.heightPx,
            ratio: number.format(view.stats.size.devicePixelRatio),
          }),
    ],
    ["spike.fact.firstFrame", ms(view.firstFrameMs)],
    [
      "spike.fact.frameRate",
      view.stats === undefined || view.stats.meanFrameIntervalMs === 0
        ? "–"
        : number.format(1000 / view.stats.meanFrameIntervalMs),
    ],
    ["spike.fact.maxFrameInterval", ms(view.stats?.maxFrameIntervalMs)],
    ["spike.fact.renderTime", ms(view.stats?.meanRenderMs)],
    [
      "spike.fact.recoveries",
      t("spike.recoveries", { losses: view.losses, recoveries: view.recoveries }),
    ],
    ["spike.fact.lastRecovery", ms(view.lastRecoveryMs)],
  ];
  return (
    <dl className={styles.facts} data-testid="spike-facts">
      {rows.map(([label, value]) => (
        <div key={label} className={styles.fact}>
          <dt>{t(label)}</dt>
          <dd data-testid={label}>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
