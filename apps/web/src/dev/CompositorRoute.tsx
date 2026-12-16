// Development route of the compositor (SPEC-RND-001 T-13, `/dev/compositor`): starts the
// compositor in a worker and lets end-to-end tests draw the golden scenes in the browser
// through `window.chromavelCompositor`. `?backend=webgpu|webgl2` forces a backend.
// Exists only in development and test-hooks builds.

import "./compositor-hooks";

import {
  type CompositorBackend,
  CompositorClient,
  CompositorError,
  type CompositorInfo,
} from "@chromavel/engine-client";
import { useEffect, useState } from "react";

import { errorMessage } from "../i18n/messages";
import { type DevMessageId, t } from "./messages";
import styles from "./RenderSpikeRoute.module.css";

type View =
  | { status: "starting" }
  | { status: "ready"; info: CompositorInfo }
  | { status: "failed"; code: string; debug: string };

const BACKENDS: readonly CompositorBackend[] = ["auto", "webgpu", "webgl2"];

function backendOption(): CompositorBackend {
  const value = new URLSearchParams(location.search).get("backend");
  return BACKENDS.find((backend) => backend === value) ?? "auto";
}

const statusMessage: Record<View["status"], DevMessageId> = {
  starting: "compositor.status.starting",
  ready: "compositor.status.ready",
  failed: "compositor.status.failed",
};

export function CompositorRoute() {
  const [view, setView] = useState<View>({ status: "starting" });

  useEffect(() => {
    let cancelled = false;
    CompositorClient.start(backendOption()).then(
      (client) => {
        if (cancelled) return;
        window.chromavelCompositor = {
          draw: async (job) => {
            const image = await client.draw(job);
            return { width: image.width, height: image.height, rgba: Array.from(image.rgba) };
          },
        };
        setView({ status: "ready", info: client.info });
      },
      (reason: unknown) => {
        if (cancelled) return;
        const error =
          reason instanceof CompositorError
            ? { code: reason.code, debug: reason.message }
            : { code: "gpu.error", debug: String(reason) };
        setView({ status: "failed", ...error });
      },
    );
    return () => {
      cancelled = true;
      delete window.chromavelCompositor;
    };
  }, []);

  return (
    <main className={styles.page}>
      <h1>{t("compositor.title")}</h1>
      <p>{t("compositor.intro")}</p>
      <nav aria-label={t("compositor.options")}>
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
        </ul>
      </nav>
      {view.status === "failed" && (
        <section role="alert" aria-labelledby="compositor-failed-title">
          <h2 id="compositor-failed-title">
            {errorMessage({ code: view.code, severity: "error" })}
          </h2>
          <details>
            <summary>{t("spike.details")}</summary>
            <pre data-testid="compositor-failure-detail">{view.debug}</pre>
          </details>
        </section>
      )}
      <p role="status" data-testid="compositor-status">
        {t(statusMessage[view.status])}
      </p>
      {view.status === "ready" && (
        <dl className={styles.facts}>
          <div className={styles.fact}>
            <dt>{t("spike.fact.backend")}</dt>
            <dd data-testid="compositor.fact.backend">{view.info.backend}</dd>
          </div>
          <div className={styles.fact}>
            <dt>{t("spike.fact.adapter")}</dt>
            <dd data-testid="compositor.fact.adapter">{view.info.adapter || "–"}</dd>
          </div>
        </dl>
      )}
    </main>
  );
}
