// Bootstraps apps/web: starts the engine in its worker and renders its status (M1.3).
// Development and test-hooks builds also serve the rendering spike (M1.4) at
// `/dev/render-spike`; routing proper arrives with M1.5.

import { startEngine } from "@chromavel/engine-client";
import { lazy, StrictMode, Suspense } from "react";
import { createRoot } from "react-dom/client";

import { EngineStatus } from "./app/EngineStatus";
import { installTestHooks } from "./app/test-hooks";
import { t } from "./i18n/messages";

const root = document.getElementById("root");
if (root === null) throw new Error("index.html has no #root element");

// Time from start to `ready` (SPEC-ENG-003 TR-7), read by T-11 through the User Timing API.
performance.mark("engine:start");
const client = startEngine({
  config: {
    locale: navigator.language,
    debug: import.meta.env.DEV || import.meta.env.MODE === "test-hooks",
  },
});
client.ready.then(
  () => performance.measure("engine:ready", "engine:start"),
  () => undefined,
);
installTestHooks(client);

/** Development routes are compiled out of production builds. */
const developmentRoutes = import.meta.env.DEV || import.meta.env.MODE === "test-hooks";
const RenderSpikeRoute =
  developmentRoutes && location.pathname === "/dev/render-spike"
    ? lazy(async () => ({ default: (await import("./dev/RenderSpikeRoute")).RenderSpikeRoute }))
    : null;

document.title = t("app.title");
createRoot(root).render(
  <StrictMode>
    <main>
      <h1>{t("app.title")}</h1>
      <EngineStatus client={client} />
      {RenderSpikeRoute !== null && (
        <Suspense>
          <RenderSpikeRoute />
        </Suspense>
      )}
    </main>
  </StrictMode>,
);
