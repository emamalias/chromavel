// The application's long-lived services, created once at start-up (main.tsx) and given to
// components through context, so that tests can supply their own.

import type { EngineClient } from "@chromavel/engine-client";
import { createContext, useContext } from "react";
import type { StoreApi } from "zustand/vanilla";

import type { ThemeState } from "../stores/theme";

export interface Services {
  client: EngineClient;
  theme: StoreApi<ThemeState>;
}

export const ServicesContext = createContext<Services | null>(null);

export function useServices(): Services {
  const services = useContext(ServicesContext);
  if (services === null) throw new Error("useServices outside ServicesContext");
  return services;
}
