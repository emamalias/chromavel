// Services for component and unit tests: real stores and registry, no engine.
import { createStore } from "zustand/vanilla";

import type { Services } from "../app/services";
import type { CommandContext } from "../commands/context";
import { type CommandRegistry, createCommandRegistry, type Scope } from "../commands/registry";
import type { EngineState } from "../stores/engine";
import { createPreferencesStore } from "../stores/preferences";
import { createThemeStore } from "../stores/theme";
import { createUiStore } from "../stores/ui";

export function testServices(commands: CommandRegistry = createCommandRegistry()): Services {
  return {
    engine: createStore<EngineState>(() => ({ status: "starting", info: null, failure: null })),
    client: null,
    projects: null,
    jobs: null,
    inspector: null,
    theme: createThemeStore(null, { dataset: {} }),
    preferences: createPreferencesStore(null),
    ui: createUiStore(),
    commands,
    applePlatform: false,
  };
}

export function testContext(scope: Scope, services: Services = testServices()): CommandContext {
  return {
    scope,
    services,
    openNewDesign: () => undefined,
    openFile: () => undefined,
    goHome: () => undefined,
  };
}
