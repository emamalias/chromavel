// The view-model stores of SPEC-ENG-003 (section 7, "Client API", `viewModels`): vanilla
// Zustand stores that only the client writes. Each applies the engine's patches in revision
// order; on a revision gap it ignores patches until a snapshot from `GetViewModel` arrives.

import { createStore, type StoreApi } from "zustand/vanilla";

import type {
  ArtboardLabelsState,
  DocumentInfo,
  GuidesState,
  HistoryState,
  LayerRow,
  NodeId,
  PagesState,
  RulersState,
  SelectionState,
  ToolState,
  ViewModelKind,
  ViewModelPatch,
  ViewOptions,
  ViewOptionsState,
  ViewportState,
} from "./generated/protocol";

/** The layers panel: rows in panel order, and the same rows by node. */
export interface LayerTreeState {
  revision: number;
  rows: readonly LayerRow[];
  byId: ReadonlyMap<NodeId, LayerRow>;
}

/** A view model sent as a full state. */
export interface ModelState<S> {
  revision: number;
  state: S;
}

export interface ViewModelStores {
  layerTree: StoreApi<LayerTreeState>;
  selection: StoreApi<ModelState<SelectionState>>;
  history: StoreApi<ModelState<HistoryState>>;
  documentInfo: StoreApi<ModelState<DocumentInfo | null>>;
  viewport: StoreApi<ModelState<ViewportState>>;
  tool: StoreApi<ModelState<ToolState>>;
  guides: StoreApi<ModelState<GuidesState>>;
  viewOptions: StoreApi<ModelState<ViewOptionsState>>;
  rulers: StoreApi<ModelState<RulersState | null>>;
  pages: StoreApi<ModelState<PagesState | null>>;
  artboardLabels: StoreApi<ModelState<ArtboardLabelsState>>;
}

/** The view options a session starts with (SPEC-EDT-011 FR-1). */
export const DEFAULT_VIEW_OPTIONS: ViewOptions = {
  rulers: false,
  unit: "px",
  grid: false,
  gridSpacing: 10,
  gridMajor: 10,
  pixelGrid: true,
  guides: true,
  guidesLocked: false,
  snapping: true,
  snapGuides: true,
  snapGrid: true,
  snapObjects: true,
};

/**
 * The `Selection` state of an empty selection, whose arrange commands are
 * unavailable (SPEC-EDT-007 FR-20) as the engine starts; with `ids`, a
 * selection without values whose arrange commands are available.
 */
export function emptySelection(ids: string[] = []): SelectionState {
  const arrange =
    ids.length === 0 ? { align: "selection.empty", distribute: "selection.empty" } : {};
  return {
    ids,
    bounds: null,
    schemas: [],
    common: {},
    mixed: [],
    choices: {},
    notes: {},
    arrange,
    unknownAdjustments: [],
  };
}

/** The state of every model when a session starts: empty, at revision 0. */
export function createViewModelStores(): ViewModelStores {
  return {
    layerTree: createStore<LayerTreeState>(() => ({ revision: 0, rows: [], byId: new Map() })),
    selection: createStore<ModelState<SelectionState>>(() => ({
      revision: 0,
      state: emptySelection(),
    })),
    history: createStore<ModelState<HistoryState>>(() => ({
      revision: 0,
      state: { canUndo: false, canRedo: false, lastStepUnrecorded: false },
    })),
    documentInfo: createStore<ModelState<DocumentInfo | null>>(() => ({
      revision: 0,
      state: null,
    })),
    viewport: createStore<ModelState<ViewportState>>(() => ({
      revision: 0,
      state: {
        zoom: 1,
        origin: [0, 0],
        visible: { x: 0, y: 0, width: 0, height: 0 },
        canvasSize: [0, 0],
      },
    })),
    tool: createStore<ModelState<ToolState>>(() => ({
      revision: 0,
      state: { tools: [], active: "", current: "", cursor: "default", locked: false },
    })),
    guides: createStore<ModelState<GuidesState>>(() => ({ revision: 0, state: { guides: [] } })),
    viewOptions: createStore<ModelState<ViewOptionsState>>(() => ({
      revision: 0,
      state: { options: DEFAULT_VIEW_OPTIONS, unitSize: 1 },
    })),
    rulers: createStore<ModelState<RulersState | null>>(() => ({ revision: 0, state: null })),
    pages: createStore<ModelState<PagesState | null>>(() => ({ revision: 0, state: null })),
    artboardLabels: createStore<ModelState<ArtboardLabelsState>>(() => ({
      revision: 0,
      state: { labels: [] },
    })),
  };
}

/**
 * Applies patches to the stores. `requestSnapshot` asks the engine for a full state of one
 * model and is called once per gap; its answer goes to `applySnapshot`.
 */
export class ViewModelSync {
  readonly stores: ViewModelStores;
  readonly #requestSnapshot: (model: ViewModelKind) => void;
  readonly #awaiting = new Set<ViewModelKind>();

  constructor(stores: ViewModelStores, requestSnapshot: (model: ViewModelKind) => void) {
    this.stores = stores;
    this.#requestSnapshot = requestSnapshot;
  }

  /** A patch from a `ViewModel` event: the next revision applies, a later one is a gap. */
  applyPatch(patch: ViewModelPatch): void {
    const model = patch.model;
    if (this.#awaiting.has(model)) return;
    const current = this.#revision(model);
    if (patch.revision <= current) return;
    if (patch.revision > current + 1) {
      this.#awaiting.add(model);
      this.#requestSnapshot(model);
      return;
    }
    this.#write(patch);
  }

  /** A full state from `GetViewModel`; replaces the model unless it is older. */
  applySnapshot(patch: ViewModelPatch): void {
    const model = patch.model;
    this.#awaiting.delete(model);
    if (patch.revision < this.#revision(model)) return;
    this.#write(patch);
  }

  /** The snapshot request for `model` failed; the next patch may ask again. */
  snapshotFailed(model: ViewModelKind): void {
    this.#awaiting.delete(model);
  }

  #revision(model: ViewModelKind): number {
    switch (model) {
      case "LayerTree":
        return this.stores.layerTree.getState().revision;
      case "Selection":
        return this.stores.selection.getState().revision;
      case "History":
        return this.stores.history.getState().revision;
      case "DocumentInfo":
        return this.stores.documentInfo.getState().revision;
      case "Viewport":
        return this.stores.viewport.getState().revision;
      case "Tool":
        return this.stores.tool.getState().revision;
      case "Guides":
        return this.stores.guides.getState().revision;
      case "ViewOptions":
        return this.stores.viewOptions.getState().revision;
      case "Rulers":
        return this.stores.rulers.getState().revision;
      case "Pages":
        return this.stores.pages.getState().revision;
      case "ArtboardLabels":
        return this.stores.artboardLabels.getState().revision;
    }
  }

  #write(patch: ViewModelPatch): void {
    switch (patch.model) {
      case "LayerTree":
        this.stores.layerTree.setState(applyLayers(this.stores.layerTree.getState(), patch));
        return;
      case "Selection":
        this.stores.selection.setState({ revision: patch.revision, state: patch.state });
        return;
      case "History":
        this.stores.history.setState({ revision: patch.revision, state: patch.state });
        return;
      case "DocumentInfo":
        this.stores.documentInfo.setState({ revision: patch.revision, state: patch.state });
        return;
      case "Viewport":
        this.stores.viewport.setState({ revision: patch.revision, state: patch.state });
        return;
      case "Tool":
        this.stores.tool.setState({ revision: patch.revision, state: patch.state });
        return;
      case "Guides":
        this.stores.guides.setState({ revision: patch.revision, state: patch.state });
        return;
      case "ViewOptions":
        this.stores.viewOptions.setState({ revision: patch.revision, state: patch.state });
        return;
      case "Rulers":
        this.stores.rulers.setState({ revision: patch.revision, state: patch.state });
        return;
      case "Pages":
        this.stores.pages.setState({ revision: patch.revision, state: patch.state });
        return;
      case "ArtboardLabels":
        this.stores.artboardLabels.setState({ revision: patch.revision, state: patch.state });
        return;
    }
  }
}

type LayerTreePatch = Extract<ViewModelPatch, { model: "LayerTree" }>;

function applyLayers(current: LayerTreeState, patch: LayerTreePatch): LayerTreeState {
  if (patch.reset !== undefined) {
    return {
      revision: patch.revision,
      rows: patch.reset,
      byId: new Map(patch.reset.map((row) => [row.id, row])),
    };
  }
  const byId = new Map(current.byId);
  for (const id of patch.remove ?? []) byId.delete(id);
  for (const row of patch.upsert ?? []) byId.set(row.id, row);
  const order = patch.order ?? current.rows.map((row) => row.id);
  const rows: LayerRow[] = [];
  for (const id of order) {
    const row = byId.get(id);
    if (row !== undefined) rows.push(row);
  }
  return { revision: patch.revision, rows, byId };
}
