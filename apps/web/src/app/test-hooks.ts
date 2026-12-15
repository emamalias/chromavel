// Test hooks for end-to-end tests (SPEC-ENG-003 T-12). Installed only when the engine
// reports `capabilities.testHooks`, which builds served to users never do.

import type { EngineClient, Query, QueryResult } from "@chromavel/engine-client";

export interface TestHooks {
  query(query: Query): Promise<QueryResult>;
}

declare global {
  interface Window {
    chromavelTestHooks?: TestHooks;
  }
}

export function installTestHooks(client: EngineClient): void {
  client.ready.then(
    () => {
      if (client.capabilities?.testHooks !== true) return;
      window.chromavelTestHooks = { query: (query) => client.query(query) };
    },
    () => undefined,
  );
}
