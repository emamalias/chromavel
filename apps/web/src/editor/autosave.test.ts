// SPEC-EDT-009 T-12: the autosave scheduler on a fake clock.

import { afterEach, beforeEach, expect, test, vi } from "vitest";

import {
  Autosave,
  ConflictError,
  SAVE_MAX_DELAY_MS,
  SAVE_PAUSE_MS,
  THUMBNAIL_AGE_MS,
} from "./autosave";

interface PendingSave {
  at: number;
  resolve: (thumbnailAt?: number | null) => void;
  reject: (reason: unknown) => void;
}

beforeEach(() => {
  vi.useFakeTimers({ now: 0 });
});

afterEach(() => {
  vi.useRealTimers();
});

/** An autosave whose saves wait to be resolved, recording when each started. */
function setup(thumbnailAt: number | null = null) {
  const saves: PendingSave[] = [];
  const thumbnails: number[] = [];
  const autosave = new Autosave(
    {
      now: () => Date.now(),
      setTimer: (run, ms) => setTimeout(run, ms),
      clearTimer: (timer) => {
        clearTimeout(timer as ReturnType<typeof setTimeout>);
      },
      save: () =>
        new Promise((resolve, reject) => {
          saves.push({
            at: Date.now(),
            resolve: (stored = null) => {
              resolve({ thumbnailAt: stored });
            },
            reject,
          });
        }),
      thumbnail: () => {
        thumbnails.push(Date.now());
        return Promise.resolve();
      },
    },
    { thumbnailAt },
  );
  return { autosave, saves, thumbnails };
}

/** Lets the promise reactions after a save's answer run. */
async function settle() {
  await vi.advanceTimersByTimeAsync(0);
}

function last<T>(items: T[]): T {
  const item = items.at(-1);
  if (item === undefined) throw new Error("none");
  return item;
}

test("a save starts 1 s after the last change", async () => {
  const { autosave, saves } = setup();
  autosave.changed();
  await vi.advanceTimersByTimeAsync(600);
  autosave.changed();
  await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS - 1);
  expect(saves).toHaveLength(0);
  await vi.advanceTimersByTimeAsync(1);
  expect(saves.map((save) => save.at)).toEqual([600 + SAVE_PAUSE_MS]);
});

test("continuous changes save at 5 s after the first", async () => {
  const { autosave, saves } = setup();
  for (let t = 0; t < 7000; t += 300) {
    if (saves.length === 0) autosave.changed();
    await vi.advanceTimersByTimeAsync(300);
  }
  expect(saves[0]?.at).toBe(SAVE_MAX_DELAY_MS);
});

test("one save at a time; changes during it save after it with the pause", async () => {
  const { autosave, saves } = setup();
  autosave.changed();
  await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS);
  expect(saves).toHaveLength(1);
  autosave.changed();
  await vi.advanceTimersByTimeAsync(3000);
  expect(saves).toHaveLength(1);
  last(saves).resolve();
  await settle();
  // The change came 3 s ago: the pause has passed, the 5 s limit has not.
  expect(saves).toHaveLength(2);
  expect(last(saves).at).toBe(SAVE_PAUSE_MS + 3000);
});

test("changes during a save that reach 5 s save at once when it ends", async () => {
  const { autosave, saves } = setup();
  autosave.changed();
  await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS);
  // A long save, with changes all through it.
  for (let i = 0; i < 20; i += 1) {
    autosave.changed();
    await vi.advanceTimersByTimeAsync(300);
  }
  last(saves).resolve();
  await settle();
  expect(saves).toHaveLength(2);
  expect(last(saves).at).toBe(SAVE_PAUSE_MS + 6000);
});

test("a short pause after a save follows the 1 s rule", async () => {
  const { autosave, saves } = setup();
  autosave.changed();
  await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS);
  autosave.changed();
  last(saves).resolve();
  await settle();
  expect(saves).toHaveLength(1);
  await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS);
  expect(saves).toHaveLength(2);
});

test("flush saves at once, and once more after a running save", async () => {
  const { autosave, saves } = setup();
  const idle = vi.fn();
  void autosave.flush().then(idle);
  await settle();
  // Nothing unsaved: no save, at once idle.
  expect(saves).toHaveLength(0);
  expect(idle).toHaveBeenCalledOnce();

  autosave.changed();
  const flushed = vi.fn();
  void autosave.flush().then(flushed);
  expect(saves).toHaveLength(1);
  autosave.changed();
  void autosave.flush();
  last(saves).resolve();
  await settle();
  // The change during the save is saved at once, without the pause.
  expect(saves).toHaveLength(2);
  expect(flushed).not.toHaveBeenCalled();
  last(saves).resolve();
  await settle();
  expect(flushed).toHaveBeenCalledOnce();
  expect(autosave.state).toBe("saved");
});

test("a conflict stops saving for good", async () => {
  const { autosave, saves } = setup();
  autosave.changed();
  void autosave.flush();
  last(saves).reject(new ConflictError());
  await settle();
  expect(autosave.lost).toBe(true);
  expect(autosave.state).toBe("failed");
  autosave.changed();
  autosave.retry();
  await autosave.flush();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(saves).toHaveLength(1);
});

test("a failed save is retried at the next change and on Try again", async () => {
  const { autosave, saves } = setup();
  autosave.changed();
  await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS);
  last(saves).reject(new Error("quota"));
  await settle();
  expect(autosave.state).toBe("failed");
  expect(autosave.failure).toEqual(new Error("quota"));
  expect(autosave.mustConfirmLeaving).toBe(true);
  // No timer retries it by itself.
  await vi.advanceTimersByTimeAsync(10_000);
  expect(saves).toHaveLength(1);

  autosave.retry();
  expect(saves).toHaveLength(2);
  last(saves).reject(new Error("quota"));
  await settle();

  autosave.changed();
  await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS);
  expect(saves).toHaveLength(3);
  // Still failed while the next save runs.
  expect(autosave.state).toBe("failed");
  last(saves).resolve();
  await settle();
  expect(autosave.state).toBe("saved");
  expect(autosave.failure).toBeNull();
  expect(autosave.mustConfirmLeaving).toBe(false);
});

test("the unsaved state drives the status and the question on closing", async () => {
  const { autosave, saves } = setup();
  expect(autosave.state).toBe("saved");
  expect(autosave.mustConfirmLeaving).toBe(false);
  autosave.changed();
  expect(autosave.unsaved).toBe(true);
  expect(autosave.state).toBe("saving");
  expect(autosave.mustConfirmLeaving).toBe(true);
  await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS);
  // A change during the save stays unsaved after it.
  autosave.changed();
  last(saves).resolve();
  await settle();
  expect(autosave.unsaved).toBe(true);
  expect(autosave.state).toBe("saving");
  await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS);
  last(saves).resolve();
  await settle();
  expect(autosave.unsaved).toBe(false);
  expect(autosave.state).toBe("saved");
  expect(autosave.mustConfirmLeaving).toBe(false);
});

test("the thumbnail: after the first save, when the stored one is old, and on leaving", async () => {
  const { autosave, saves, thumbnails } = setup(0);
  const save = async (thumbnailAt: number | null) => {
    autosave.changed();
    await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS);
    last(saves).resolve(thumbnailAt);
    await settle();
  };
  await save(0);
  expect(thumbnails).toEqual([SAVE_PAUSE_MS]);
  // The stored thumbnail is the one just made: no new one within 30 s.
  await save(SAVE_PAUSE_MS);
  expect(thumbnails).toHaveLength(1);
  await vi.advanceTimersByTimeAsync(THUMBNAIL_AGE_MS);
  await save(SAVE_PAUSE_MS);
  expect(thumbnails).toHaveLength(2);
  await autosave.leave();
  expect(thumbnails).toHaveLength(3);
});

test("leaving saves an unsaved change first, then makes the thumbnail; no saves after", async () => {
  const { autosave, saves, thumbnails } = setup(null);
  autosave.changed();
  const left = vi.fn();
  void autosave.leave().then(left);
  expect(saves).toHaveLength(1);
  expect(thumbnails).toHaveLength(0);
  last(saves).resolve(null);
  await settle();
  expect(left).toHaveBeenCalledOnce();
  // One after the first save, one for leaving.
  expect(thumbnails).toHaveLength(2);
  autosave.changed();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(saves).toHaveLength(1);
});

test("leaving after a failed save tries once more and makes no thumbnail when that fails", async () => {
  const { autosave, saves, thumbnails } = setup(null);
  autosave.changed();
  void autosave.flush();
  last(saves).reject(new Error("io"));
  await settle();
  const left = autosave.leave();
  expect(saves).toHaveLength(2);
  last(saves).reject(new Error("io"));
  await left;
  expect(thumbnails).toHaveLength(0);
  expect(autosave.mustConfirmLeaving).toBe(true);
});
