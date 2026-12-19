// The project lock (SPEC-EDT-009 FR-36 – FR-38): the exclusive Web Lock
// `chromavel.project.<projectId>`, held by the editor from before it reads the stored
// document until it leaves the project. It is taken when free; "Open here" asks the holder
// to let go, waits up to 2 s, then steals it. A lock that was stolen ends with its
// request's `AbortError`, which the holder reports as the lock lost (FR-39).

/** How long "Open here" waits for the holder before stealing the lock (FR-38). */
export const TAKE_OVER_WAIT_MS = 2000;

export function lockName(id: string): string {
  return `chromavel.project.${id}`;
}

/** What the lock needs of `navigator.locks`. */
export interface LockManagerLike {
  request(
    name: string,
    options: LockOptions,
    callback: (lock: Lock | null) => unknown,
  ): Promise<unknown>;
}

/** The message "Open here" posts on `chromavel.projects` (FR-38). */
export interface ReleaseMessage {
  type: "release";
  id: string;
}

export function isReleaseMessage(data: unknown): data is ReleaseMessage {
  return (
    typeof data === "object" &&
    data !== null &&
    (data as { type?: unknown }).type === "release" &&
    typeof (data as { id?: unknown }).id === "string"
  );
}

export class ProjectLock {
  readonly #release: () => void;
  #granted = false;
  #ended = false;
  #onLost: (() => void) | null = null;

  private constructor(release: () => void) {
    this.#release = release;
  }

  /**
   * Requests the lock of project `id`: `"ifAvailable"` resolves with `null` when another
   * holds it; `"steal"` takes it from the holder; `"wait"` waits for it until `signal`
   * aborts, and then rejects with the signal's reason.
   */
  static request(
    locks: LockManagerLike,
    id: string,
    mode: "ifAvailable" | "wait" | "steal",
    signal?: AbortSignal,
  ): Promise<ProjectLock | null> {
    const options: LockOptions =
      mode === "ifAvailable"
        ? { mode: "exclusive", ifAvailable: true }
        : mode === "steal"
          ? { mode: "exclusive", steal: true }
          : { mode: "exclusive", ...(signal !== undefined && { signal }) };
    return new Promise((resolve, reject) => {
      let release: () => void = () => undefined;
      const held = new Promise<void>((done) => {
        release = done;
      });
      const lock = new ProjectLock(() => {
        release();
      });
      locks
        .request(lockName(id), options, (granted) => {
          if (granted === null) {
            resolve(null);
            return undefined;
          }
          lock.#granted = true;
          resolve(lock);
          return held;
        })
        .then(
          () => {
            lock.#end(false);
          },
          (error: unknown) => {
            // Rejected before it was granted: the wait was aborted.
            if (!lock.#granted) {
              reject(error instanceof Error ? error : new Error(String(error)));
              return;
            }
            // Rejected while held: stolen (FR-39).
            lock.#end(true);
          },
        );
    });
  }

  /** Called once if the lock is taken from this holder. */
  set onLost(listener: (() => void) | null) {
    this.#onLost = listener;
  }

  get held(): boolean {
    return this.#granted && !this.#ended;
  }

  /** Lets go of the lock; not a loss. */
  release(): void {
    this.#ended = true;
    this.#release();
  }

  #end(stolen: boolean): void {
    if (this.#ended) return;
    this.#ended = true;
    if (stolen) this.#onLost?.();
  }
}

/**
 * "Open here" (FR-38): posts `release` for `id`, waits up to `TAKE_OVER_WAIT_MS` for the
 * lock, and steals it if it is still held.
 */
export async function takeOver(
  locks: LockManagerLike,
  id: string,
  channel: Pick<BroadcastChannel, "postMessage"> | null,
  waitMs = TAKE_OVER_WAIT_MS,
): Promise<ProjectLock> {
  channel?.postMessage({ type: "release", id } satisfies ReleaseMessage);
  const controller = new AbortController();
  const timer = setTimeout(() => {
    controller.abort();
  }, waitMs);
  try {
    const lock = await ProjectLock.request(locks, id, "wait", controller.signal);
    if (lock !== null) return lock;
  } catch {
    // Still held after the wait.
  } finally {
    clearTimeout(timer);
  }
  const stolen = await ProjectLock.request(locks, id, "steal");
  if (stolen === null) throw new Error("the lock could not be stolen");
  return stolen;
}
