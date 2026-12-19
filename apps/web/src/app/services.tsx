// The application's long-lived services, created once at start-up (main.tsx) and given to
// components through context, so that tests can supply their own.

import type { EngineClient, JobHost, ProjectsClient } from "@chromavel/engine-client";
import { createContext, useContext } from "react";
import type { StoreApi } from "zustand/vanilla";

import type { CommandRegistry } from "../commands/registry";
import type { InspectorState } from "../dev/inspector";
import type { EngineState } from "../stores/engine";
import type { PreferencesState } from "../stores/preferences";
import type { ThemeState } from "../stores/theme";
import type { UiState } from "../stores/ui";

export interface Services {
  engine: StoreApi<EngineState>;
  /** The engine client, for the development panel; `null` in component tests. */
  client: EngineClient | null;
  /** The project store in the job worker (SPEC-EDT-009); `null` in component tests. */
  projects: ProjectsClient | null;
  /** The job worker, for reading an image's size (SPEC-EDT-009 FR-67); `null` in component
   * tests. */
  jobs: Pick<JobHost, "run"> | null;
  /** The bridge inspector's records: development and test-hooks builds only, else `null`. */
  inspector: StoreApi<InspectorState> | null;
  theme: StoreApi<ThemeState>;
  /** Preferences kept on this device (SPEC-EDT-006 FR-39). */
  preferences: StoreApi<PreferencesState>;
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
