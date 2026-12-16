// Test hooks for end-to-end tests (SPEC-ENG-003 T-3, T-4, T-9, T-12). Installed only when
// the engine reports `capabilities.testHooks`, which builds served to users never do.

import {
  type Command,
  type CommandOutcome,
  createViewModelStores,
  type DocumentInfo,
  type EngineClient,
  type HistoryState,
  type LayerRow,
  type Query,
  type QueryResult,
  type SelectionState,
  type ViewModelPatch,
  ViewModelSync,
} from "@chromavel/engine-client";

/** The state of each view-model store, named as in the shared script. */
export interface StoreStates {
  LayerTree: readonly LayerRow[];
  Selection: SelectionState;
  History: HistoryState;
  DocumentInfo: DocumentInfo | null;
}

/** A full `LayerTree` snapshot, timed in its two halves (TR-3). */
export interface SnapshotTiming {
  rows: number;
  /** From the request to the answer: the engine builds it and it crosses the worker boundary. */
  produceMs: number;
  /** Applying it to a fresh set of stores. */
  applyMs: number;
}

export interface TestHooks {
  query(query: Query): Promise<QueryResult>;
  dispatch(command: Command): Promise<CommandOutcome>;
  stores(): StoreStates;
  /** The `ViewModel` patches received since the last call. */
  takePatches(): ViewModelPatch[];
  timeLayerSnapshot(): Promise<SnapshotTiming>;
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
      let patches: ViewModelPatch[] = [];
      client.on("ViewModel", (event) => {
        patches.push(event.patch);
      });
      const stores = client.viewModels;
      window.chromavelTestHooks = {
        query: (query) => client.query(query),
        dispatch: (command) => client.dispatch(command),
        stores: () => ({
          LayerTree: stores.layerTree.getState().rows,
          Selection: stores.selection.getState().state,
          History: stores.history.getState().state,
          DocumentInfo: stores.documentInfo.getState().state,
        }),
        takePatches: () => {
          const taken = patches;
          patches = [];
          return taken;
        },
        timeLayerSnapshot: async () => {
          const start = performance.now();
          const result = await client.query({ type: "GetViewModel", model: "LayerTree" });
          const answered = performance.now();
          if (result.type !== "ViewModel") throw new Error(`unexpected ${result.type}`);
          const fresh = new ViewModelSync(createViewModelStores(), () => undefined);
          fresh.applySnapshot(result.patch);
          const applied = performance.now();
          return {
            rows: fresh.stores.layerTree.getState().byId.size,
            produceMs: answered - start,
            applyMs: applied - answered,
          };
        },
      };
    },
    () => undefined,
  );
}
