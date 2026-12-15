// The application's long-lived services, created once at start-up (main.tsx) and given to
// components through context, so that tests can supply their own.

import { createContext, useContext } from "react";
import type { StoreApi } from "zustand/vanilla";

import type { CommandRegistry } from "../commands/registry";
import type { EngineState } from "../stores/engine";
import type { ThemeState } from "../stores/theme";
import type { UiState } from "../stores/ui";

export interface Services {
  engine: StoreApi<EngineState>;
  theme: StoreApi<ThemeState>;
  ui: StoreApi<UiState>;
  commands: CommandRegistry;
  /** Whether the command modifier is Cmd rather than Ctrl. */
  applePlatform: boolean;
}

export const ServicesContext = createContext<Services | null>(null);

export function useServices(): Services {
  const services = useContext(ServicesContext);
  if (services === null) throw new Error("useServices outside ServicesContext");
  return services;
}
