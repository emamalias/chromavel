// The stored project open in the editor (SPEC-EDT-009 FR-20 – FR-34): reading it and
// loading it into the engine, with the outcomes the editor shows (loading, "Design not
// found", "This design can't be opened"); then autosave on `DocumentDirty`, the immediate
// saves of FR-31, the `beforeunload` question of FR-32 and the thumbnail of FR-34; and
// leaving it (FR-26). The engine holds one document, so one session is current at a
// time: a session acquired while another is current opens once the other has left.

import {
  type EngineClient,
  EngineRequestError,
  type LoadReport,
  type ProjectRecord,
  ProjectRequestError,
  type ProjectsClient,
} from "@chromavel/engine-client";
import { createStore, type StoreApi } from "zustand/vanilla";

import { Autosave, ConflictError, type SaveState } from "./autosave";
import { isReleaseMessage, type LockManagerLike, ProjectLock, takeOver } from "./project-lock";

/** The thumbnail's longer side (FR-14). */
export const THUMBNAIL_SIDE = 512;
/** The longest leaving waits for its save and thumbnail (FR-26). */
export const LEAVE_TIMEOUT_MS = 2000;

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

/** Why a stored project cannot be opened (FR-23). */
export type CannotOpen =
  /** Saved by a newer version of Chromavel. */
  | { reason: "tooNew"; fileVersion: number; supportedVersion: number }
  /** The stored document is missing or does not load. */
  | { reason: "damaged" }
  /** The project store failed; `code` names how. */
  | { reason: "storage"; code: string };

export type SessionView =
  | { phase: "loading" }
  | { phase: "notFound" }
  /** Another tab holds the project's lock (FR-37). */
  | { phase: "elsewhere" }
  | ({ phase: "cannotOpen"; download: boolean } & CannotOpen)
  | { phase: "open"; record: ProjectRecord };

export interface SessionState {
  view: SessionView;
  save: SaveState;
  /** The failed save's error code (FR-42), while `save` is `"failed"`. */
  failure: string | null;
  /** Another tab has the project (FR-39, FR-40). */
  lost: boolean;
  /** When the stored document was last written (ms since the epoch), for FR-69. */
  lastSaved: number | null;
  /** The storage estimate is at `NEARLY_FULL` or more (FR-44). */
  nearlyFull: boolean;
}

export type SessionClient = Pick<
  EngineClient,
  "dispatch" | "query" | "on" | "renderThumbnail" | "onStatusChange" | "status"
>;

export type SessionProjects = Pick<
  ProjectsClient,
  "read" | "save" | "setThumbnail" | "raw" | "pack" | "estimate"
>;

/** Usage of the quota from which storage is nearly full (FR-44). */
export const NEARLY_FULL = 0.9;

/** `chromavel.projects` as the lock uses it: "Open here" posts `release` on it (FR-38). */
export type ReleaseChannel = Pick<
  BroadcastChannel,
  "postMessage" | "addEventListener" | "removeEventListener"
>;

export interface SessionOptions {
  /** Shown once after opening when the load report is not clean (FR-24). */
  onReport?: (report: LoadReport) => void;
  /** The page whose visibility, `pagehide` and `beforeunload` the session follows. */
  window?: Window;
  now?: () => number;
  /** `navigator.locks`; without it the save sequence alone guards the project (FR-40). */
  locks?: LockManagerLike | null;
  channel?: ReleaseChannel | null;
}

/** Whether a load report noticed nothing (FR-24). */
export function cleanReport(report: LoadReport): boolean {
  return (
    report.migrations.length === 0 &&
    report.unknownKinds.length === 0 &&
    report.unknownAdjustments.length === 0 &&
    report.unknownMembers === 0 &&
    report.clamped === 0 &&
    report.missingFonts.length === 0
  );
}

function time(value: string | null): number | null {
  if (value === null) return null;
  const ms = Date.parse(value);
  return Number.isNaN(ms) ? null : ms;
}

function errorCode(error: unknown): string {
  if (error instanceof ProjectRequestError || error instanceof EngineRequestError) {
    return error instanceof ProjectRequestError ? error.code : error.error.code;
  }
  return "project.storage_failed";
}

function numberParam(error: EngineRequestError, name: string): number {
  const value = error.error.params?.[name];
  return typeof value === "number" ? value : 0;
}

export class ProjectSession {
  readonly id: string;
  readonly store: StoreApi<SessionState>;
  readonly #client: SessionClient;
  readonly #projects: SessionProjects;
  readonly #options: SessionOptions;
  readonly #view: Window | null;
  #autosave: Autosave | null = null;
  #saveSeq = 0;
  #cleanup: (() => void)[] = [];
  #left: Promise<void> | null = null;
  #lock: ProjectLock | null = null;
  /** Holders of the session (`acquireSession`); it leaves when the last lets go. */
  holders = 0;

  constructor(
    id: string,
    client: SessionClient,
    projects: SessionProjects,
    options: SessionOptions = {},
  ) {
    this.id = id;
    this.#client = client;
    this.#projects = projects;
    this.#options = options;
    this.#view = options.window ?? (typeof window === "undefined" ? null : window);
    this.store = createStore<SessionState>(() => ({
      view: { phase: "loading" },
      save: "saved",
      failure: null,
      lost: false,
      lastSaved: null,
      nearlyFull: false,
    }));
  }

  get left(): boolean {
    return this.#left !== null;
  }

  /**
   * Takes the project's lock, reads the project and loads it into the engine (FR-20 –
   * FR-24, FR-36); with `here`, takes the lock from the tab that holds it (FR-38).
   */
  async open(here = false): Promise<void> {
    const view = await this.#lockAndLoad(here);
    if (this.left) {
      this.#lock?.release();
      return;
    }
    this.store.setState({ view });
    if (view.phase === "open") this.#start(view.record);
    else if (view.phase !== "elsewhere") this.#lock?.release();
  }

  /** "Open here" (FR-38). */
  openHere(): Promise<void> {
    this.store.setState({ view: { phase: "loading" } });
    return this.open(true);
  }

  async #lockAndLoad(here: boolean): Promise<SessionView> {
    if (!UUID.test(this.id)) return { phase: "notFound" };
    const locks = this.#options.locks ?? null;
    if (locks !== null) {
      const lock = here
        ? await takeOver(locks, this.id, this.#options.channel ?? null)
        : await ProjectLock.request(locks, this.id, "ifAvailable");
      if (lock === null) return { phase: "elsewhere" };
      this.#lock = lock;
      lock.onLost = () => {
        this.#lose();
      };
    }
    return this.#load();
  }

  async #load(): Promise<SessionView> {
    let stored: Awaited<ReturnType<SessionProjects["read"]>>;
    try {
      stored = await this.#projects.read(this.id);
    } catch (error) {
      const code = errorCode(error);
      if (code === "project.not_found") return { phase: "notFound" };
      return { phase: "cannotOpen", download: false, reason: "storage", code };
    }
    const { record, bytes } = stored;
    if (bytes === null) return { phase: "cannotOpen", download: false, reason: "damaged" };
    if (this.left) return { phase: "loading" };
    try {
      const outcome = await this.#client.dispatch({
        type: "LoadDocument",
        bytes,
        formatVersion: record.formatVersion,
      });
      if (outcome.report !== undefined && !cleanReport(outcome.report)) {
        this.#options.onReport?.(outcome.report);
      }
    } catch (error) {
      if (error instanceof EngineRequestError && error.error.code === "format.too_new") {
        return {
          phase: "cannotOpen",
          download: true,
          reason: "tooNew",
          fileVersion: numberParam(error, "fileVersion"),
          supportedVersion: numberParam(error, "supportedVersion"),
        };
      }
      return { phase: "cannotOpen", download: true, reason: "damaged" };
    }
    return { phase: "open", record };
  }

  #start(record: ProjectRecord): void {
    this.#saveSeq = record.saveSeq;
    this.store.setState({ lastSaved: time(record.modified) });
    this.#checkEstimate();
    const autosave = new Autosave(
      {
        now: this.#options.now ?? Date.now,
        setTimer: (run, ms) => setTimeout(run, ms),
        clearTimer: (timer) => {
          clearTimeout(timer as ReturnType<typeof setTimeout>);
        },
        save: () => this.#save(),
        thumbnail: () => this.#thumbnail(),
      },
      {
        thumbnailAt: time(record.thumbnailAt),
        onChange: () => {
          this.store.setState({
            save: autosave.state,
            failure: autosave.failure === null ? null : errorCode(autosave.failure),
            lost: autosave.lost,
          });
        },
      },
    );
    this.#autosave = autosave;
    this.#cleanup.push(
      this.#client.on("DocumentDirty", () => {
        autosave.changed();
      }),
      // No save after the engine failed (FR-69).
      this.#client.onStatusChange(() => {
        if (this.#client.status === "failed" || this.#client.status === "disposed") {
          autosave.dispose();
        }
      }),
    );
    const channel = this.#options.channel ?? null;
    if (channel !== null) {
      const onMessage = (event: MessageEvent) => {
        if (isReleaseMessage(event.data) && event.data.id === this.id) void this.#handOver();
      };
      channel.addEventListener("message", onMessage);
      this.#cleanup.push(() => {
        channel.removeEventListener("message", onMessage);
      });
    }
    const view = this.#view;
    if (view === null) return;
    const flush = () => {
      void autosave.flush();
    };
    const hidden = () => {
      if (view.document.visibilityState === "hidden") flush();
    };
    const beforeUnload = (event: BeforeUnloadEvent) => {
      if (!autosave.mustConfirmLeaving) return;
      event.preventDefault();
    };
    view.document.addEventListener("visibilitychange", hidden);
    view.addEventListener("pagehide", flush);
    view.addEventListener("beforeunload", beforeUnload);
    this.#cleanup.push(() => {
      view.document.removeEventListener("visibilitychange", hidden);
      view.removeEventListener("pagehide", flush);
      view.removeEventListener("beforeunload", beforeUnload);
    });
  }

  /** FR-29: the engine serializes, the job worker writes; the bytes are transferred. */
  async #save(): Promise<{ thumbnailAt: number | null }> {
    const result = await this.#client.query({ type: "SerializeDocument" });
    if (result.type !== "Document") throw new Error(`unexpected ${result.type}`);
    try {
      const record = await this.#projects.save(
        this.id,
        this.#saveSeq,
        result.bytes,
        result.formatVersion,
      );
      this.#saveSeq = record.saveSeq;
      this.store.setState({ lastSaved: time(record.modified) });
      return { thumbnailAt: time(record.thumbnailAt) };
    } catch (error) {
      this.#checkEstimate();
      if (error instanceof ProjectRequestError) {
        if (error.code === "project.conflict") throw new ConflictError();
        // After a claim, the claimed value is this writer's (FR-8).
        const claimed = error.params?.saveSeq;
        if (typeof claimed === "number") this.#saveSeq = claimed;
      }
      throw error;
    }
  }

  async #thumbnail(): Promise<void> {
    const png = await this.#client.renderThumbnail(THUMBNAIL_SIDE).catch(() => null);
    if (png === null) return;
    await this.#projects.setThumbnail(this.id, png).catch(() => undefined);
  }

  /** Reads the storage estimate for the nearly-full warning (FR-44). */
  #checkEstimate(): void {
    this.#projects.estimate().then(
      ({ usage, quota }) => {
        this.store.setState({ nearlyFull: quota > 0 && usage / quota >= NEARLY_FULL });
      },
      () => undefined,
    );
  }

  /** Another tab asked for the project (FR-38): save, let go of the lock, and stop. */
  async #handOver(): Promise<void> {
    await this.#autosave?.flush();
    this.#lock?.release();
    this.#lose();
  }

  /** The lock is gone: no more saves, and the lost-lock dialog (FR-39). */
  #lose(): void {
    if (this.left) return;
    this.#autosave?.markLost();
    this.store.setState({ lost: true, save: "failed" });
  }

  /**
   * "Download a copy" (FR-43): a project file of the document as the engine holds it, with
   * the assets the store has; `missing` counts those it lacked. Works after a failed save
   * and after the lock was lost.
   */
  async copy(): Promise<{ file: Uint8Array; missing: number }> {
    const result = await this.#client.query({ type: "SerializeDocument" });
    if (result.type !== "Document") throw new Error(`unexpected ${result.type}`);
    return this.#projects.pack(this.id, {
      bytes: result.bytes,
      formatVersion: result.formatVersion,
    });
  }

  /** "Try again" (FR-42). */
  retry(): void {
    this.#autosave?.retry();
  }

  /** The stored `document.json` as it is, for "Download the stored data" (FR-23). */
  raw(): Promise<Uint8Array | null> {
    return this.#projects.raw(this.id).catch(() => null);
  }

  /**
   * Leaves the project (FR-26): a save if a change is unsaved, then the thumbnail, waiting
   * at most `LEAVE_TIMEOUT_MS`; no saves afterwards.
   */
  leave(): Promise<void> {
    if (this.#left !== null) return this.#left;
    const autosave = this.#autosave;
    const work = autosave === null ? Promise.resolve() : autosave.leave();
    this.#left = Promise.race([
      work,
      new Promise<void>((resolve) => setTimeout(resolve, LEAVE_TIMEOUT_MS)),
    ]).finally(() => {
      autosave?.dispose();
      this.#lock?.release();
      for (const cleanup of this.#cleanup) cleanup();
      this.#cleanup = [];
    });
    return this.#left;
  }
}

let current: ProjectSession | null = null;
const currentListeners = new Set<() => void>();

function setCurrent(session: ProjectSession | null): void {
  current = session;
  for (const listener of currentListeners) listener();
}

/** Subscribes to changes of the current session (`useSyncExternalStore`). */
export function subscribeCurrentSession(listener: () => void): () => void {
  currentListeners.add(listener);
  return () => {
    currentListeners.delete(listener);
  };
}

/** The current session, whether or not it has left. */
export function currentSession(): ProjectSession | null {
  return current;
}
/** The previous session's leaving, which the next session's opening waits for. */
let leaving: Promise<void> = Promise.resolve();
let release: ReturnType<typeof setTimeout> | null = null;

/**
 * The session of project `id`, opening it when it is not current. A session let go of by
 * `releaseSession` leaves on the next task unless it is acquired again before, so that a
 * remount (React's strict mode) keeps it.
 */
export function acquireSession(id: string, create: () => ProjectSession): ProjectSession {
  if (release !== null) {
    clearTimeout(release);
    release = null;
  }
  if (current !== null && current.id === id && !current.left) {
    current.holders += 1;
    return current;
  }
  if (current !== null) leaving = current.leave();
  const session = create();
  session.holders = 1;
  setCurrent(session);
  void leaving.then(() => session.open());
  return session;
}

export function releaseSession(session: ProjectSession): void {
  session.holders -= 1;
  if (session.holders > 0 || session !== current) return;
  release = setTimeout(() => {
    release = null;
    if (session.holders > 0 || session !== current) return;
    setCurrent(null);
    leaving = session.leave();
  }, 0);
}

/** Leaves the current project, for navigation away from the editor (FR-26, FR-68). */
export function leaveCurrentSession(): Promise<void> {
  return current?.leave() ?? Promise.resolve();
}
