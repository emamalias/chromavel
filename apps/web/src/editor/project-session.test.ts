// @vitest-environment jsdom
// SPEC-EDT-009 T-17 (the editor's part, without the interface) and the session's wiring of
// T-12: opening a stored project by its ID, with its outcomes; saves through the save
// sequence; a conflict; the immediate save of a hidden page; `beforeunload`; the thumbnail
// on leaving; and one current session at a time.

import {
  type Command,
  type CommandOutcome,
  EngineRequestError,
  type EngineStatus,
  type LoadReport,
  type ProjectRecord,
  ProjectRequestError,
  type Query,
  type QueryResult,
} from "@chromavel/engine-client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { SAVE_PAUSE_MS } from "./autosave";
import {
  acquireSession,
  currentSession,
  leaveCurrentSession,
  ProjectSession,
  releaseSession,
  type SessionClient,
  type SessionProjects,
} from "./project-session";

const ID = "00000000-0000-4000-8000-000000000001";
const OTHER = "00000000-0000-4000-8000-000000000002";

const CLEAN: LoadReport = {
  sourceVersion: 1,
  migrations: [],
  unknownKinds: [],
  unknownMembers: 0,
  clamped: 0,
  missingFonts: [],
};

function record(id: string, saveSeq = 0): ProjectRecord {
  return {
    id,
    name: "Poster",
    created: "2026-12-19T10:00:00Z",
    modified: "2026-12-19T10:00:00Z",
    size: 10,
    artboard: [100, 100],
    formatVersion: 1,
    documentId: "d",
    assets: [],
    thumbnail: null,
    thumbnailAt: null,
    saveSeq,
    exported: false,
  };
}

/** An engine client that records commands, answers `SerializeDocument` and emits events. */
function fakeClient(options: { load?: () => CommandOutcome | EngineRequestError } = {}) {
  const commands: Command[] = [];
  const handlers = new Map<string, Set<(event: unknown) => void>>();
  const statusListeners = new Set<() => void>();
  let status: EngineStatus = "ready";
  let serial = 0;
  const client: SessionClient = {
    get status() {
      return status;
    },
    dispatch: (command: Command) => {
      commands.push(command);
      if (command.type === "LoadDocument") {
        const outcome = options.load?.() ?? { type: "CommandOutcome", created: [], report: CLEAN };
        return outcome instanceof Error ? Promise.reject(outcome) : Promise.resolve(outcome);
      }
      return Promise.resolve({ type: "CommandOutcome", created: [] });
    },
    query: (query: Query): Promise<QueryResult> => {
      if (query.type !== "SerializeDocument") return Promise.reject(new Error(query.type));
      serial += 1;
      return Promise.resolve({
        type: "Document",
        bytes: new TextEncoder().encode(`{"serial":${String(serial)}}`),
        formatVersion: 1,
      });
    },
    on: ((type: string, handler: (event: unknown) => void) => {
      const set = handlers.get(type) ?? new Set();
      handlers.set(type, set);
      set.add(handler);
      return () => {
        set.delete(handler);
      };
    }) as SessionClient["on"],
    onStatusChange: (listener) => {
      statusListeners.add(listener);
      return () => {
        statusListeners.delete(listener);
      };
    },
    renderThumbnail: () => Promise.resolve(new Uint8Array([137, 80, 78, 71])),
  };
  return {
    client,
    commands,
    dirty: () => {
      for (const handler of handlers.get("DocumentDirty") ?? []) {
        handler({ type: "DocumentDirty", revision: "r" });
      }
    },
    fail: () => {
      status = "failed";
      for (const listener of statusListeners) listener();
    },
  };
}

/** A project store with one project, whose save sequence it checks. */
function fakeProjects(stored: { record: ProjectRecord; bytes: Uint8Array | null } | null) {
  let current = stored?.record ?? null;
  const saves: { saveSeq: number; text: string }[] = [];
  const thumbnails: number[] = [];
  let failNext: ProjectRequestError | null = null;
  const projects: SessionProjects = {
    read: (id) => {
      if (stored === null || current?.id !== id) {
        return Promise.reject(new ProjectRequestError({ code: "project.not_found" }));
      }
      return Promise.resolve({ record: current, bytes: stored.bytes });
    },
    save: (id, saveSeq, bytes) => {
      saves.push({ saveSeq, text: new TextDecoder().decode(bytes) });
      if (failNext !== null) {
        const error = failNext;
        failNext = null;
        return Promise.reject(error);
      }
      if (current?.saveSeq !== saveSeq) {
        return Promise.reject(new ProjectRequestError({ code: "project.conflict" }));
      }
      current = { ...current, saveSeq: saveSeq + 1 };
      return Promise.resolve(current);
    },
    setThumbnail: (id, png) => {
      thumbnails.push(png.length);
      return Promise.resolve(current ?? record(id));
    },
    raw: () => Promise.resolve(stored?.bytes ?? null),
  };
  return {
    projects,
    saves,
    thumbnails,
    /** Another writer: the stored sequence moves on. */
    bump: () => {
      if (current !== null) current = { ...current, saveSeq: current.saveSeq + 1 };
    },
    failNext: (error: ProjectRequestError) => {
      failNext = error;
    },
  };
}

const BYTES = new TextEncoder().encode("{}");

/** Sessions follow the page's events until they leave; each test's leave after it. */
const sessions: ProjectSession[] = [];
class TestSession extends ProjectSession {
  constructor(...args: ConstructorParameters<typeof ProjectSession>) {
    super(...args);
    sessions.push(this);
  }
}

beforeEach(() => {
  vi.useFakeTimers({ now: Date.parse("2026-12-19T10:00:00Z") });
});

afterEach(async () => {
  await leaveCurrentSession();
  await Promise.all(sessions.splice(0).map((session) => session.leave()));
  vi.useRealTimers();
});

async function opened(session: ProjectSession) {
  await session.open();
  return session.store.getState().view;
}

test("an ID that is not a UUID, or without a record, is not found", async () => {
  const { client, commands } = fakeClient();
  const { projects } = fakeProjects(null);
  expect(await opened(new TestSession("new", client, projects))).toEqual({ phase: "notFound" });
  expect(await opened(new TestSession(ID, client, projects))).toEqual({ phase: "notFound" });
  expect(commands).toEqual([]);
});

test("a record without a stored document can't be opened, without a download", async () => {
  const { client, commands } = fakeClient();
  const { projects } = fakeProjects({ record: record(ID), bytes: null });
  expect(await opened(new TestSession(ID, client, projects))).toEqual({
    phase: "cannotOpen",
    download: false,
    reason: "damaged",
  });
  expect(commands).toEqual([]);
});

test("a damaged document can't be opened and offers the stored data", async () => {
  const { client } = fakeClient({
    load: () => new EngineRequestError({ code: "format.corrupt", severity: "error" }),
  });
  const { projects } = fakeProjects({ record: record(ID), bytes: BYTES });
  const session = new TestSession(ID, client, projects);
  expect(await opened(session)).toEqual({
    phase: "cannotOpen",
    download: true,
    reason: "damaged",
  });
  expect(await session.raw()).toEqual(BYTES);
});

test("a document from a newer version names both versions", async () => {
  const { client } = fakeClient({
    load: () =>
      new EngineRequestError({
        code: "format.too_new",
        severity: "error",
        params: { fileVersion: 3, supportedVersion: 1 },
      }),
  });
  const { projects } = fakeProjects({ record: record(ID), bytes: BYTES });
  expect(await opened(new TestSession(ID, client, projects))).toEqual({
    phase: "cannotOpen",
    download: true,
    reason: "tooNew",
    fileVersion: 3,
    supportedVersion: 1,
  });
});

test("a storage failure can't be opened and names its code", async () => {
  const { client } = fakeClient();
  const projects: SessionProjects = {
    ...fakeProjects(null).projects,
    read: () => Promise.reject(new ProjectRequestError({ code: "project.storage_unavailable" })),
  };
  expect(await opened(new TestSession(ID, client, projects))).toEqual({
    phase: "cannotOpen",
    download: false,
    reason: "storage",
    code: "project.storage_unavailable",
  });
});

test("opening loads the stored bytes with the record's format version; the report once", async () => {
  const migrated = { ...CLEAN, migrations: [0] };
  const { client, commands } = fakeClient({
    load: () => ({ type: "CommandOutcome", created: [], report: migrated }),
  });
  const { projects } = fakeProjects({ record: { ...record(ID), formatVersion: 0 }, bytes: BYTES });
  const onReport = vi.fn();
  const view = await opened(new TestSession(ID, client, projects, { onReport }));
  expect(view.phase).toBe("open");
  expect(commands).toEqual([{ type: "LoadDocument", bytes: BYTES, formatVersion: 0 }]);
  expect(onReport).toHaveBeenCalledExactlyOnceWith(migrated);

  // A clean report shows nothing.
  const clean = fakeClient();
  const quiet = vi.fn();
  await opened(new TestSession(ID, clean.client, projects, { onReport: quiet }));
  expect(quiet).not.toHaveBeenCalled();
});

test("changes are saved with the save sequence; a conflict stops saving", async () => {
  const { client, dirty } = fakeClient();
  const store = fakeProjects({ record: record(ID, 4), bytes: BYTES });
  const session = new TestSession(ID, client, store.projects);
  await session.open();
  dirty();
  expect(session.store.getState().save).toBe("saving");
  await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS);
  expect(store.saves).toEqual([{ saveSeq: 4, text: '{"serial":1}' }]);
  expect(session.store.getState().save).toBe("saved");
  // The first save of the session makes the thumbnail.
  expect(store.thumbnails).toEqual([4]);

  dirty();
  await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS);
  expect(store.saves.at(-1)).toEqual({ saveSeq: 5, text: '{"serial":2}' });

  // Another tab wrote: the next save conflicts, and nothing is saved after it (FR-40).
  store.bump();
  dirty();
  await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS);
  expect(session.store.getState()).toMatchObject({ save: "failed", lost: true });
  dirty();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(store.saves).toHaveLength(3);
});

test("a failed save shows its code and keeps the claimed sequence", async () => {
  const { client, dirty } = fakeClient();
  const store = fakeProjects({ record: record(ID, 2), bytes: BYTES });
  const session = new TestSession(ID, client, store.projects);
  await session.open();
  // The write failed after its claim: the claimed value is this writer's (FR-8).
  store.bump();
  store.failNext(
    new ProjectRequestError({ code: "project.quota_exceeded", params: { saveSeq: 3 } }),
  );
  dirty();
  await vi.advanceTimersByTimeAsync(SAVE_PAUSE_MS);
  expect(session.store.getState()).toMatchObject({
    save: "failed",
    failure: "project.quota_exceeded",
    lost: false,
  });
  session.retry();
  await vi.advanceTimersByTimeAsync(0);
  expect(store.saves.at(-1)?.saveSeq).toBe(3);
  expect(session.store.getState()).toMatchObject({ save: "saved", failure: null });
});

test("a hidden page saves at once; beforeunload asks only while a change is unsaved", async () => {
  const { client, dirty } = fakeClient();
  const store = fakeProjects({ record: record(ID), bytes: BYTES });
  const session = new TestSession(ID, client, store.projects, { window });
  await session.open();
  const unload = () => {
    const event = new Event("beforeunload", { cancelable: true });
    window.dispatchEvent(event);
    return event.defaultPrevented;
  };
  expect(unload()).toBe(false);
  dirty();
  expect(unload()).toBe(true);

  const visibility = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
  document.dispatchEvent(new Event("visibilitychange"));
  visibility.mockRestore();
  await vi.advanceTimersByTimeAsync(0);
  expect(store.saves).toHaveLength(1);
  expect(unload()).toBe(false);

  dirty();
  window.dispatchEvent(new Event("pagehide"));
  await vi.advanceTimersByTimeAsync(0);
  expect(store.saves).toHaveLength(2);
});

test("leaving saves, stores the thumbnail and stops; no save after the engine failed", async () => {
  const { client, dirty } = fakeClient();
  const store = fakeProjects({ record: { ...record(ID), thumbnailAt: null }, bytes: BYTES });
  const session = new TestSession(ID, client, store.projects, { window });
  await session.open();
  dirty();
  await session.leave();
  expect(store.saves).toHaveLength(1);
  // After the session's first save, and on leaving.
  expect(store.thumbnails).toHaveLength(2);
  dirty();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(store.saves).toHaveLength(1);

  const failing = fakeClient();
  const other = fakeProjects({ record: record(ID), bytes: BYTES });
  const broken = new TestSession(ID, failing.client, other.projects);
  await broken.open();
  failing.dirty();
  failing.fail();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(other.saves).toEqual([]);
});

test("one session is current: a remount keeps it, another project waits for it to leave", async () => {
  const { client, commands, dirty } = fakeClient();
  const store = fakeProjects({ record: record(ID), bytes: BYTES });
  const first = acquireSession(ID, () => new TestSession(ID, client, store.projects));
  await vi.advanceTimersByTimeAsync(0);
  // Strict mode: released and acquired again in the same task.
  releaseSession(first);
  const again = acquireSession(ID, () => new TestSession(ID, client, store.projects));
  expect(again).toBe(first);
  await vi.advanceTimersByTimeAsync(0);
  expect(first.left).toBe(false);
  expect(commands.filter((command) => command.type === "LoadDocument")).toHaveLength(1);

  // An unsaved change is saved before the next project replaces the document.
  dirty();
  const other = fakeProjects({ record: record(OTHER), bytes: BYTES });
  releaseSession(again);
  const second = acquireSession(OTHER, () => new TestSession(OTHER, client, other.projects));
  expect(currentSession()).toBe(second);
  await vi.advanceTimersByTimeAsync(0);
  expect(first.left).toBe(true);
  expect(store.saves).toHaveLength(1);
  expect(second.store.getState().view.phase).toBe("open");
  expect(commands.filter((command) => command.type === "LoadDocument")).toHaveLength(2);

  // Let go of for good: it leaves on the next task.
  releaseSession(second);
  await vi.advanceTimersByTimeAsync(0);
  expect(second.left).toBe(true);
  expect(currentSession()).toBeNull();
});
