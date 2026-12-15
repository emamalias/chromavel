// Bootstraps apps/web: applies the locale and theme, starts the engine in its worker
// (SPEC-ENG-003) and renders the routes (SPEC-EDT-010).

import "./styles/global.css";
import "@chromavel/ui/tokens.css";

import { startEngine } from "@chromavel/engine-client";
import { RouterProvider } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { developmentBuild } from "./app/build";
import { createAppRouter } from "./app/router";
import { ServicesContext } from "./app/services";
import { installTestHooks } from "./app/test-hooks";
import { registerAppCommands } from "./commands/app-commands";
import { createCommandRegistry } from "./commands/registry";
import { isApplePlatform } from "./commands/shortcuts";
import { applyLocale } from "./i18n/locale";
import { locales } from "./i18n/messages";
import { createEngineStore } from "./stores/engine";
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

// Time from start to `ready` (SPEC-ENG-003 TR-7), read by T-11 through the User Timing API.
performance.mark("engine:start");
const client = startEngine({
  config: {
    locale,
    debug: developmentBuild,
  },
});
client.ready.then(
  () => performance.measure("engine:ready", "engine:start"),
  () => undefined,
);
installTestHooks(client);

const commands = createCommandRegistry();
registerAppCommands(commands);

const router = createAppRouter();
const services = {
  engine: createEngineStore(client),
  theme,
  ui: createUiStore(),
  commands,
  applePlatform: isApplePlatform(navigator.platform),
};

createRoot(root).render(
  <StrictMode>
    <ServicesContext value={services}>
      <RouterProvider router={router} />
    </ServicesContext>
  </StrictMode>,
);
