// Bootstraps apps/web: applies the locale and theme, checks that the browser can run the
// application (SPEC-EDT-010 FR-30), then starts the engine in its worker (SPEC-ENG-003) and
// renders the routes (SPEC-EDT-010).

import "./styles/global.css";
import "@chromavel/ui/tokens.css";

import { PROJECTS_CHANNEL, ProjectsClient, startEngine } from "@chromavel/engine-client";
import { RouterProvider } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { developmentBuild } from "./app/build";
import { ErrorBoundary } from "./app/ErrorBoundary";
import { createAppRouter } from "./app/router";
import { RecoveryScreen } from "./app/screens/RecoveryScreen";
import { UnsupportedScreen } from "./app/screens/UnsupportedScreen";
import { type Services, ServicesContext } from "./app/services";
import { checkSupport } from "./app/support";
import { installTestHooks } from "./app/test-hooks";
import { registerAppCommands } from "./commands/app-commands";
import { createCommandRegistry } from "./commands/registry";
import { isApplePlatform } from "./commands/shortcuts";
import { createInspector } from "./dev/inspector";
import { lastExport } from "./features/export/deliver";
import { connectViewOptions } from "./features/guides/view-options";
import { applyLocale } from "./i18n/locale";
import { locales } from "./i18n/messages";
import { createEngineStore } from "./stores/engine";
import { createPreferencesStore } from "./stores/preferences";
import { browserStorage, createThemeStore, syncThemeAcrossTabs } from "./stores/theme";
import { createUiStore } from "./stores/ui";

const root = document.getElementById("root");
if (root === null) throw new Error("index.html has no #root element");

const locale = applyLocale({
  requested: navigator.languages,
  available: locales,
  search: location.search,
  allowPseudo: developmentBuild,
});

// The theme override was applied by public/theme-init.js; the store takes it from here.
const theme = createThemeStore(browserStorage(), document.documentElement);
syncThemeAcrossTabs(theme, window);

const missing = checkSupport(window);
// The development routes do not need graphics, so they skip the device check.
const developmentRoute = developmentBuild && location.pathname.startsWith("/dev/");

createRoot(root).render(
  <StrictMode>
    {missing.length > 0 && !developmentRoute ? (
      <UnsupportedScreen missing={missing} />
    ) : (
      <ErrorBoundary fallback={(error) => <RecoveryScreen error={error} />}>
        <ServicesContext value={startApplication()}>
          <RouterProvider router={createAppRouter()} />
        </ServicesContext>
      </ErrorBoundary>
    )}
  </StrictMode>,
);

/** Starts the engine and creates the application's services. */
function startApplication(): Services {
  // Time from start to `ready` (SPEC-ENG-003 TR-7), read by T-18 through the User Timing API.
  performance.mark("engine:start");
  // Written out like the development routes' condition, so that production builds drop the
  // inspector (SPEC-ENG-003 section 8).
  const inspector =
    import.meta.env.DEV || import.meta.env.MODE === "test-hooks" ? createInspector() : null;
  const { client, jobs } = startEngine(
    {
      config: {
        locale,
        debug: developmentBuild,
        readOnly: false,
        applePlatform: isApplePlatform(navigator.platform),
      },
    },
    inspector?.wrap,
  );
  client.ready.then(
    () => performance.measure("engine:ready", "engine:start"),
    () => undefined,
  );
  const projects =
    jobs === null
      ? null
      : new ProjectsClient(
          jobs,
          typeof BroadcastChannel === "undefined" ? null : new BroadcastChannel(PROJECTS_CHANNEL),
        );
  installTestHooks(client, jobs, projects, lastExport);

  const commands = createCommandRegistry();
  registerAppCommands(commands);
  const preferences = createPreferencesStore(browserStorage());
  // SPEC-EDT-011 FR-3: before the editor opens a document.
  connectViewOptions(client, preferences);
  return {
    engine: createEngineStore(client),
    client,
    projects,
    jobs,
    inspector: inspector?.store ?? null,
    theme,
    preferences,
    ui: createUiStore(),
    commands,
    applePlatform: isApplePlatform(navigator.platform),
  };
}
