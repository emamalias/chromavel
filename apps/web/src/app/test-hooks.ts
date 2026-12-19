// Test hooks for end-to-end tests (SPEC-ENG-003 T-3, T-4, T-9, T-12; SPEC-RND-001 T-13). Installed only when
// the engine reports `capabilities.testHooks`, which builds served to users never do.

import {
  type CapturedImage,
  type CaptureRequest,
  type Command,
  type CommandOutcome,
  createViewModelStores,
  type DocumentInfo,
  type EngineClient,
  type EngineEvent,
  type HistoryState,
  type HostReply,
  type JobHost,
  type LayerRow,
  type Query,
  type QueryResult,
  type SelectionState,
  type ViewModelPatch,
  ViewModelSync,
  type ViewportState,
} from "@chromavel/engine-client";

import { canvasBackingSize } from "../editor/canvas-host";

/** The state of each view-model store, named as in the shared script. */
export interface StoreStates {
  LayerTree: readonly LayerRow[];
  Selection: SelectionState;
  History: HistoryState;
  DocumentInfo: DocumentInfo | null;
}

export type FrameStats = Extract<EngineEvent, { type: "FrameStats" }>;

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
  /** The `FrameStats` events received since the last call (SPEC-EDT-001 T-10). */
  takeFrameStats(): FrameStats[];
  /** The viewport store (SPEC-EDT-001). */
  viewport(): ViewportState;
  /** The canvas's device-pixel size last sent to the engine; `null` before (T-8). */
  canvasBackingSize(): [number, number] | null;
  timeLayerSnapshot(): Promise<SnapshotTiming>;
  /**
   * The canvas's frame at a size and exact view, or the first artboard exported, once
   * the session has settled (SPEC-RND-001 T-13).
   */
  capture(request: CaptureRequest): Promise<CapturedImage>;
  /** Loses the canvas's WebGL2 context and restores it (TD-42). */
  loseContext(): Promise<void>;
  /** The job worker and its OPFS asset store (SPEC-AST-001). */
  assets: {
    /** Stored hashes. */
    list(): Promise<string[]>;
    /** The store conformance cases on a scratch OPFS store; `null` when all pass. */
    conformance(): Promise<string | null>;
    /** A `DecodeImage` job, without its pixels. */
    decode(hash: string, maxDimension: number): Promise<DecodeSummary>;
  };
}

/** A `DecodeImage` reply, with the pixels' length instead of the pixels. */
export type DecodeSummary =
  | { type: "Decoded"; width: number; height: number; levels: number; bytes: number }
  | { type: "Failed"; code: string };

function summary(reply: HostReply): DecodeSummary {
  switch (reply.type) {
    case "Decoded":
    case "Imported":
      return {
        type: "Decoded",
        width: reply.image.width,
        height: reply.image.height,
        levels: reply.image.levels,
        bytes: reply.image.pixels.length,
      };
    case "Failed":
      return { type: "Failed", code: reply.error.code };
    case "Font":
    case "AssetsChecked":
      return { type: "Failed", code: "bridge.malformed_message" };
  }
}

declare global {
  interface Window {
    chromavelTestHooks?: TestHooks;
  }
}

export function installTestHooks(client: EngineClient, jobs: JobHost | null): void {
  client.ready.then(
    () => {
      if (client.capabilities?.testHooks !== true) return;
      let patches: ViewModelPatch[] = [];
      client.on("ViewModel", (event) => {
        patches.push(event.patch);
      });
      let frames: FrameStats[] = [];
      client.on("FrameStats", (event) => {
        frames.push(event);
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
        viewport: () => stores.viewport.getState().state,
        canvasBackingSize,
        capture: (request) => client.debugCapture(request),
        loseContext: () => client.debugLoseContext(),
        takePatches: () => {
          const taken = patches;
          patches = [];
          return taken;
        },
        takeFrameStats: () => {
          const taken = frames;
          frames = [];
          return taken;
        },
        assets: {
          list: () => jobs?.list() ?? Promise.resolve([]),
          conformance: () => jobs?.conformance() ?? Promise.resolve("no job worker"),
          decode: async (hash, maxDimension) =>
            summary(
              (await jobs?.run({
                type: "Job",
                job: { type: "DecodeImage", hash, maxDimension },
              })) ?? {
                type: "Failed",
                error: { code: "no job worker", severity: "error" },
              },
            ),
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
