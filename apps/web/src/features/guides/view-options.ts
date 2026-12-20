// The view options on this device (SPEC-EDT-011 FR-3): the stored options are sent once,
// when the engine is ready and before a document opens, and every change the `ViewOptions`
// view model reports is stored. Options the engine refuses leave its defaults.

import type {
  Command,
  CommandOutcome,
  ModelState,
  ViewOptionsState,
} from "@chromavel/engine-client";
import type { StoreApi } from "zustand/vanilla";

import type { PreferencesState } from "../../stores/preferences";

/** What the view options need of the engine client. */
export interface ViewOptionsClient {
  ready: Promise<unknown>;
  dispatch: (command: Command) => Promise<CommandOutcome>;
  viewModels: { viewOptions: StoreApi<ModelState<ViewOptionsState>> };
}

/** Starts keeping the view options; returns a function that stops it. */
export function connectViewOptions(
  client: ViewOptionsClient,
  preferences: StoreApi<PreferencesState>,
): () => void {
  let stopped = false;
  let unsubscribe: () => void = () => undefined;
  const follow = () => {
    if (stopped) return;
    unsubscribe = client.viewModels.viewOptions.subscribe((model, previous) => {
      if (model.revision !== previous.revision) {
        preferences.getState().setViewOptions(model.state.options);
      }
    });
  };
  client.ready.then(
    async () => {
      const stored = preferences.getState().viewOptions;
      if (stored !== undefined) {
        // Sent before anything else the editor sends, so before a document opens.
        await client.dispatch({ type: "SetViewOptions", options: stored }).catch(() => undefined);
      }
      follow();
    },
    () => undefined,
  );
  return () => {
    stopped = true;
    unsubscribe();
  };
}
