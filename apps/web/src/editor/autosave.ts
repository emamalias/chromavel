// The autosave scheduler of an open project (SPEC-EDT-009 FR-28 – FR-34): when to save,
// one save at a time, the immediate saves, the unsaved state behind `beforeunload` and the
// status bar, and when to refresh the thumbnail. The clock, the save and the thumbnail are
// given to it, so that T-12 runs it on a fake clock; the project session (project-session.ts)
// gives it the engine and the project store.

/** A save's pause after the last change, and the longest a change stays unsaved (FR-28). */
export const SAVE_PAUSE_MS = 1000;
export const SAVE_MAX_DELAY_MS = 5000;
/** A stored thumbnail older than this is refreshed after a completed save (FR-34). */
export const THUMBNAIL_AGE_MS = 30_000;

/** What the status bar shows (FR-33). */
export type SaveState = "saved" | "saving" | "failed";

/** A save's rejection when another writer has the project (FR-40). */
export class ConflictError extends Error {
  constructor() {
    super("project.conflict");
    this.name = "ConflictError";
  }
}

export interface AutosaveDeps {
  now(): number;
  setTimer(run: () => void, ms: number): unknown;
  clearTimer(timer: unknown): void;
  /**
   * Serializes the document and stores it; resolves with the stored thumbnail's time (ms
   * since the epoch, `null` without one) once the record is updated (FR-29). Rejects with
   * `ConflictError` when another writer has the project (FR-40), with anything else on failure.
   */
  save(): Promise<{ thumbnailAt: number | null }>;
  /** Renders the thumbnail and stores it; never rejects (FR-34). */
  thumbnail(): Promise<void>;
}

export interface AutosaveOptions {
  /** The stored thumbnail's time when the project was opened (FR-34). */
  thumbnailAt: number | null;
  /** Called whenever `state`, `unsaved`, `failure` or `lost` may have changed. */
  onChange?: () => void;
}

export class Autosave {
  readonly #deps: AutosaveDeps;
  readonly #onChange: () => void;
  /** Changes received, and the count the last completed save had serialized. */
  #changes = 0;
  #savedChanges = 0;
  /** When the first unsaved change not in a running save arrived, and the last change. */
  #firstUnsaved: number | null = null;
  #lastChange = 0;
  #timer: unknown = null;
  #running: Promise<void> | null = null;
  /** A save was asked for at once while one ran (FR-30, FR-31). */
  #urgent = false;
  /** The last save's rejection while it is the latest outcome (FR-42). */
  #failure: unknown = null;
  /** Another writer has the project: no more saves (FR-39, FR-40). */
  #lost = false;
  /** Left or disposed: no more saves. */
  #closed = false;
  #thumbnailAt: number | null;
  #thumbnailDone = false;
  #idle: (() => void)[] = [];

  constructor(deps: AutosaveDeps, options: AutosaveOptions) {
    this.#deps = deps;
    this.#thumbnailAt = options.thumbnailAt;
    this.#onChange = options.onChange ?? (() => undefined);
  }

  /** A change is unsaved from its `DocumentDirty` until a save that serialized it ends. */
  get unsaved(): boolean {
    return this.#changes !== this.#savedChanges;
  }

  get state(): SaveState {
    if (this.#failure !== null || this.#lost) return "failed";
    return this.unsaved || this.#running !== null ? "saving" : "saved";
  }

  /** The last save's rejection, until a save completes. */
  get failure(): unknown {
    return this.#failure;
  }

  get lost(): boolean {
    return this.#lost;
  }

  /** Whether closing the page loses something, so that it asks first (FR-32). */
  get mustConfirmLeaving(): boolean {
    return this.unsaved || this.#running !== null || this.#failure !== null;
  }

  get #saving(): boolean {
    return !this.#closed && !this.#lost;
  }

  /** A `DocumentDirty` event (FR-28). */
  changed(): void {
    if (!this.#saving) return;
    const now = this.#deps.now();
    this.#changes += 1;
    this.#lastChange = now;
    this.#firstUnsaved ??= now;
    if (this.#running === null) this.#schedule();
    this.#onChange();
  }

  /**
   * Saves at once if a change is unsaved (FR-31): the page became hidden, the editor is
   * left, the lock is handed over. Resolves when no save runs or is due, or a save failed.
   */
  flush(): Promise<void> {
    if (this.#saving && this.unsaved) {
      if (this.#running === null) this.#start();
      else this.#urgent = true;
    }
    return this.#whenIdle();
  }

  /** "Try again" (FR-42): saves now if a change is unsaved. */
  retry(): void {
    if (this.#saving && this.unsaved && this.#running === null) this.#start();
  }

  /** Leaving the editor (FR-26): the save, then the thumbnail; no saves afterwards. */
  async leave(): Promise<void> {
    await this.flush();
    const stored = this.#saving && this.#failure === null;
    this.dispose();
    if (stored) await this.#deps.thumbnail();
  }

  /** The lock went to another tab (FR-39): no more saves, and the state is failed. */
  markLost(): void {
    if (this.#lost) return;
    this.#lost = true;
    this.#cancelTimer();
    this.#onChange();
    this.#settle();
  }

  /** Stops saving without a save (after leaving, or once the engine failed: FR-69). */
  dispose(): void {
    this.#closed = true;
    this.#cancelTimer();
    this.#settle();
  }

  #cancelTimer(): void {
    if (this.#timer !== null) this.#deps.clearTimer(this.#timer);
    this.#timer = null;
  }

  #schedule(): void {
    this.#cancelTimer();
    if (!this.unsaved) return;
    const first = this.#firstUnsaved ?? this.#lastChange;
    const at = Math.min(this.#lastChange + SAVE_PAUSE_MS, first + SAVE_MAX_DELAY_MS);
    const delay = at - this.#deps.now();
    if (delay <= 0) {
      this.#start();
      return;
    }
    this.#timer = this.#deps.setTimer(() => {
      this.#timer = null;
      this.#start();
    }, delay);
  }

  #start(): void {
    this.#cancelTimer();
    const serialized = this.#changes;
    this.#firstUnsaved = null;
    this.#urgent = false;
    const running = this.#deps.save().then(
      ({ thumbnailAt }) => {
        this.#savedChanges = Math.max(this.#savedChanges, serialized);
        this.#failure = null;
        this.#saved(thumbnailAt);
      },
      (reason: unknown) => {
        if (reason instanceof ConflictError) this.#lost = true;
        else this.#failure = reason;
      },
    );
    this.#running = running;
    this.#onChange();
    void running.then(() => {
      this.#running = null;
      // Changes made during the save (FR-30); after a failure they wait for the next
      // change or "Try again" (FR-42).
      if (this.#saving && this.#failure === null && this.unsaved) {
        const first = this.#firstUnsaved;
        const due =
          this.#urgent || (first !== null && this.#deps.now() >= first + SAVE_MAX_DELAY_MS);
        if (due) this.#start();
        else this.#schedule();
      }
      this.#onChange();
      this.#settle();
    });
  }

  /** The thumbnail after the session's first save, and when the stored one is old (FR-34). */
  #saved(thumbnailAt: number | null): void {
    if (thumbnailAt !== null) this.#thumbnailAt = Math.max(this.#thumbnailAt ?? 0, thumbnailAt);
    const now = this.#deps.now();
    const old = this.#thumbnailAt === null || now - this.#thumbnailAt > THUMBNAIL_AGE_MS;
    if (this.#thumbnailDone && !old) return;
    this.#thumbnailDone = true;
    this.#thumbnailAt = now;
    void this.#deps.thumbnail();
  }

  #isIdle(): boolean {
    if (this.#running !== null) return false;
    return !this.#saving || this.#failure !== null || !this.unsaved || this.#timer === null;
  }

  #whenIdle(): Promise<void> {
    if (this.#isIdle()) return Promise.resolve();
    return new Promise((resolve) => {
      this.#idle.push(resolve);
    });
  }

  #settle(): void {
    if (!this.#isIdle()) return;
    const waiting = this.#idle;
    this.#idle = [];
    for (const resolve of waiting) resolve();
  }
}
