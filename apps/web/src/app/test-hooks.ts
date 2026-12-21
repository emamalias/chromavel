// Test hooks for end-to-end tests (SPEC-ENG-003 T-3, T-4, T-9, T-12; SPEC-RND-001 T-13;
// the project store's faults of SPEC-EDT-009 section 7). Installed only when
// the engine reports `capabilities.testHooks`, which builds served to users never do.

import {
  type ArtboardLabelsState,
  type CapturedImage,
  type CaptureRequest,
  type Command,
  type CommandOutcome,
  createViewModelStores,
  type DocumentInfo,
  type EngineClient,
  type EngineEvent,
  type GuidesState,
  type HistoryState,
  type HostReply,
  type InputEvent,
  type JobHost,
  type LayerRow,
  type PagesState,
  type ProjectRecord,
  type ProjectsClient,
  type Query,
  type QueryResult,
  type RulersState,
  type SelectionState,
  type ViewModelPatch,
  ViewModelSync,
  type ViewOptionsState,
  type ViewportState,
} from "@chromavel/engine-client";

import { canvasBackingSize } from "../editor/canvas-host";

/** The state of each view-model store, named as in the shared script. */
export interface StoreStates {
  LayerTree: readonly LayerRow[];
  Selection: SelectionState;
  History: HistoryState;
  DocumentInfo: DocumentInfo | null;
  Guides: GuidesState;
  ViewOptions: ViewOptionsState;
  Rulers: RulersState | null;
  Pages: PagesState | null;
  ArtboardLabels: ArtboardLabelsState;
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
  /** Sends input as the canvas host does, in order with `dispatch` (SPEC-EDT-011 T-15:
   * the overlay scenes' `input` steps); `time` in milliseconds. */
  input(event: InputEvent, time: number): void;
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
  /** The project store's faults (SPEC-EDT-009 section 7, T-23 – T-25, T-28). */
  projects: {
    /** Writes fail with `QuotaExceededError` or an I/O error; `null` restores them. */
    failWrites(kind: "quota" | "io" | null): Promise<void>;
    /** Writes stop after their partial file is flushed, until turned off. */
    pauseBeforeMove(on: boolean): Promise<void>;
    /** Resolves once a write stopped by `pauseBeforeMove` has flushed its partial file. */
    paused(): Promise<void>;
    /** Replaces the storage estimate; `null` restores the browser's. */
    setEstimate(usage: number | null, quota?: number): Promise<void>;
    /** Collects unused assets as of `now` (RFC 3339). */
    collect(now: string): Promise<{ assets: number; directories: number }>;
    /** The records, without their thumbnails' pixels. */
    list(): Promise<(Omit<ProjectRecord, "thumbnail"> & { thumbnail: number | null })[]>;
    /** The stored document's bytes, `null` when there is none (T-20, T-21, T-23). */
    raw(id: string): Promise<number[] | null>;
    /** Replaces the stored document with `bytes`, as damage would (T-28). */
    overwrite(id: string, bytes: number[]): Promise<void>;
    /** Stores a new design of 1920 × 1080 named `name`, without opening it; its ID (T-30). */
    create(name: string): Promise<string>;
  };
  /** Exports (SPEC-EXP-001 section 7, T-10). */
  exports: {
    /** The encode worker's replies are held until turned off. */
    pauseEncode(on: boolean): void;
    /** The last delivered file, `null` before the first. */
    last(): { name: string; mediaType: string; bytes: number[]; serial: number } | null;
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
    case "Encoded":
      return { type: "Failed", code: "bridge.malformed_message" };
  }
}

declare global {
  interface Window {
    chromavelTestHooks?: TestHooks;
  }
}

/** The project store, or one whose every request fails as a missing job worker's would. */
function projectHooks(projects: ProjectsClient | null): TestHooks["projects"] {
  const missing = () => Promise.reject(new Error("no job worker"));
  if (projects === null) {
    return {
      failWrites: missing,
      pauseBeforeMove: missing,
      paused: missing,
      setEstimate: missing,
      collect: missing,
      list: missing,
      raw: missing,
      overwrite: missing,
      create: missing,
    };
  }
  return {
    failWrites: (failWrites) => projects.injectFaults({ failWrites }),
    pauseBeforeMove: (pauseBeforeMove) => projects.injectFaults({ pauseBeforeMove }),
    paused: () => projects.paused(),
    setEstimate: (usage, quota = 0) =>
      projects.injectFaults({ estimate: usage === null ? null : { usage, quota } }),
    collect: (now) => projects.collect(now),
    list: async () =>
      (await projects.list()).map((record) => ({
        ...record,
        thumbnail: record.thumbnail?.size ?? null,
      })),
    raw: async (id) => {
      const bytes = await projects.raw(id);
      return bytes === null ? null : Array.from(bytes);
    },
    overwrite: async (id, bytes) => {
      const record = await projects.get(id);
      if (record === null) throw new Error(`no project ${id}`);
      await projects.save(id, record.saveSeq, new Uint8Array(bytes), record.formatVersion);
    },
    create: async (name) =>
      (
        await projects.create({
          name,
          pageName: "Page 1",
          artboardName: "Artboard",
          artboardSize: [1920, 1080],
          background: { type: "solid", color: [1, 1, 1, 1] },
        })
      ).id,
  };
}

/** The last delivered export, as `features/export/deliver.ts` records it. */
export type LastExport = () => {
  name: string;
  mediaType: string;
  bytes: Uint8Array;
  serial: number;
} | null;

export function installTestHooks(
  client: EngineClient,
  jobs: JobHost | null,
  projects: ProjectsClient | null,
  lastExport: LastExport = () => null,
): void {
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
        input: (event, time) => {
          client.sendInput(event, time);
        },
        stores: () => ({
          LayerTree: stores.layerTree.getState().rows,
          Selection: stores.selection.getState().state,
          History: stores.history.getState().state,
          DocumentInfo: stores.documentInfo.getState().state,
          Guides: stores.guides.getState().state,
          ViewOptions: stores.viewOptions.getState().state,
          Rulers: stores.rulers.getState().state,
          Pages: stores.pages.getState().state,
          ArtboardLabels: stores.artboardLabels.getState().state,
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
        projects: projectHooks(projects),
        exports: {
          pauseEncode: (on) => {
            client.debugHoldEncode(on);
          },
          last: () => {
            const delivery = lastExport();
            return delivery === null ? null : { ...delivery, bytes: Array.from(delivery.bytes) };
          },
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
