// SPEC-EDT-009 T-9, the worker's order (FR-9): project requests are served before queued
// engine jobs and after the running one; a pack adds one asset per step, and a save
// posted during it is served between two assets. Also storage that cannot be opened
// (FR-11) and the test hooks' faults.
import { expect, test } from "vitest";

import type { HostReply } from "../generated/protocol";
import type { FromJobs, ToJobs } from "../jobs/messages";
import { type JobModule, type JobScope, type JobServices, serveJobs } from "../jobs/serve";
import { type AssetStore, MemoryAssetStore } from "../jobs/store";
import { ProjectFailure } from "./messages";
import type { ProjectStorage } from "./serve";
import type { StorageFaults } from "./store";
import { encodeJson, fakeProjectModule, memoryStorage, type TestStorage } from "./testing";

const HASH = "cd".repeat(32);
const ASSETS = ["a", "b", "c"].map((letter) => letter.repeat(64));

const module: JobModule = {
  importJob: (bytes) => ({
    type: "Imported",
    asset: {
      hash: HASH,
      mediaType: "image/png",
      byteLength: bytes.length,
      image: { width: 1, height: 1, has_alpha: true, orientation: 1, has_color_profile: false },
      animated: false,
      cmyk: false,
    },
    image: { width: 1, height: 1, levels: 1, pixels: new Uint8Array(4) },
  }),
  decodeJob: (): HostReply => ({
    type: "Failed",
    error: { code: "asset.decode_failed", severity: "error" },
  }),
  encodeJob: (): HostReply => ({
    type: "Failed",
    error: { code: "export.encode_failed", severity: "error" },
  }),
};

class Scope implements JobScope {
  readonly posted: FromJobs[] = [];
  readonly transfers: Transferable[][] = [];
  #listener: (event: MessageEvent<ToJobs>) => void = () => undefined;

  postMessage(message: FromJobs, transfer: Transferable[] = []): void {
    this.posted.push(message);
    this.transfers.push(transfer);
  }

  addEventListener(_type: "message", listener: (event: MessageEvent<ToJobs>) => void): void {
    this.#listener = listener;
  }

  post(data: ToJobs): void {
    this.#listener(new MessageEvent("message", { data }));
  }

  async answered(count: number): Promise<void> {
    while (this.posted.length < count) await new Promise((resolve) => setTimeout(resolve, 0));
  }
}

function deferred(): { promise: Promise<void>; resolve: () => void } {
  let resolve: () => void = () => undefined;
  const promise = new Promise<void>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

function serve(
  projects: JobServices["projects"],
  store: AssetStore = new MemoryAssetStore(),
  testHooks = false,
): Scope {
  const scope = new Scope();
  serveJobs(scope, {
    module: () => Promise.resolve(module),
    store: () => Promise.resolve(store),
    scratchStore: () =>
      Promise.resolve({ store: new MemoryAssetStore(), remove: () => Promise.resolve() }),
    ...(projects && { projects }),
    testHooks,
  });
  return scope;
}

function storageWith(storage: ProjectStorage): () => Promise<ProjectStorage> {
  return () => Promise.resolve(storage);
}

/** Storage made with the worker's faults, once the first project request opens it. */
function withFaults(): {
  projects: (faults: StorageFaults) => Promise<ProjectStorage>;
  opened: Promise<TestStorage>;
} {
  let resolve: (storage: TestStorage) => void = () => undefined;
  const opened = new Promise<TestStorage>((done) => {
    resolve = done;
  });
  return {
    projects: async (faults) => {
      const made = await memoryStorage({ faults });
      resolve(made);
      return made.storage;
    },
    opened,
  };
}

test("a project request is served after the running job and before queued ones", async () => {
  const { storage } = await memoryStorage();
  const release = deferred();
  const store = new MemoryAssetStore();
  const put = store.put.bind(store);
  store.put = async (hash, bytes) => {
    await release.promise;
    await put(hash, bytes);
  };
  const scope = serve(storageWith(storage), store);
  const job = {
    type: "Job" as const,
    job: { type: "ImportAsset" as const, bytes: new Uint8Array([1]), maxDimension: 64 },
  };
  scope.post({ kind: "request", id: 1, request: job });
  await new Promise((resolve) => setTimeout(resolve, 5));
  scope.post({ kind: "list", id: 2 });
  scope.post({ kind: "project", id: 3, request: { type: "list" } });
  release.resolve();
  await scope.answered(3);
  expect(scope.posted.map((message) => `${message.kind} ${String(message.id)}`)).toEqual([
    "reply 1",
    "project 3",
    "list 2",
  ]);
});

test("a pack adds one asset per step and a save posted during it is served between two assets", async () => {
  const projectModule = fakeProjectModule();
  const { storage } = await memoryStorage({ module: projectModule });
  const created = await (async () => {
    const scope = serve(storageWith(storage));
    scope.post({
      kind: "project",
      id: 1,
      request: {
        type: "create",
        params: { name: "P", pageName: "Page", artboardName: "A", artboardSize: [10, 10] },
      },
    });
    await scope.answered(1);
    const answer = scope.posted[0];
    if (answer?.kind !== "project" || !answer.result.ok) throw new Error("not created");
    return answer.result.value as { id: string };
  })();
  const document = encodeJson({ documentId: "doc-1", name: "P", assets: ASSETS, artboard: null });
  await storage.index.update(created.id, { assets: ASSETS });
  await storage.files.write(created.id, document);
  for (const hash of ASSETS) await storage.assets.put(hash, new Uint8Array([1]));

  const firstAsset = deferred();
  const reading = deferred();
  const get = storage.assets.get.bind(storage.assets);
  let gets = 0;
  storage.assets.get = async (hash) => {
    gets += 1;
    if (gets === 1) {
      reading.resolve();
      await firstAsset.promise;
    }
    return get(hash);
  };
  const claim = storage.index.claim.bind(storage.index);
  storage.index.claim = (id, expected) => {
    projectModule.steps.push("save");
    return claim(id, expected);
  };

  const scope = serve(storageWith(storage));
  scope.post({ kind: "project", id: 1, request: { type: "pack", id: created.id } });
  await reading.promise;
  scope.post({
    kind: "project",
    id: 2,
    request: { type: "save", id: created.id, saveSeq: 0, bytes: document, formatVersion: 1 },
  });
  firstAsset.resolve();
  await scope.answered(2);
  expect(projectModule.steps).toEqual([
    `add ${ASSETS[0] ?? ""}`,
    "save",
    `add ${ASSETS[1] ?? ""}`,
    `add ${ASSETS[2] ?? ""}`,
  ]);
  expect(scope.posted.map((message) => message.id)).toEqual([2, 1]);
  const packed = scope.posted[1];
  expect(packed?.kind === "project" && packed.result.ok).toBe(true);
});

test("storage that cannot be opened fails every project request with project.storage_unavailable", async () => {
  for (const projects of [
    undefined,
    () => Promise.reject(new DOMException("denied", "SecurityError")),
    () =>
      Promise.reject(new ProjectFailure("project.storage_unavailable", "newer", { newer: true })),
  ]) {
    const scope = serve(projects);
    scope.post({ kind: "project", id: 1, request: { type: "list" } });
    await scope.answered(1);
    expect(scope.posted[0]).toMatchObject({
      kind: "project",
      result: { ok: false, error: { code: "project.storage_unavailable" } },
    });
  }
});

test("failures are answers with their codes, and bytes are transferred", async () => {
  const { storage } = await memoryStorage();
  const scope = serve(storageWith(storage));
  scope.post({ kind: "project", id: 1, request: { type: "read", id: "unknown" } });
  await scope.answered(1);
  expect(scope.posted[0]).toMatchObject({
    result: { ok: false, error: { code: "project.not_found" } },
  });
  const params = { name: "P", pageName: "Page", artboardName: "A" };
  scope.post({
    kind: "project",
    id: 2,
    request: { type: "create", params: { ...params, artboardSize: [10, 10] } },
  });
  await scope.answered(2);
  const created = scope.posted[1];
  if (created?.kind !== "project" || !created.result.ok) throw new Error("not created");
  const { id } = created.result.value as { id: string };
  scope.post({ kind: "project", id: 3, request: { type: "read", id } });
  scope.post({ kind: "project", id: 4, request: { type: "raw", id } });
  await scope.answered(4);
  expect(scope.transfers[2]).toHaveLength(1);
  expect(scope.transfers[3]).toHaveLength(1);
});

test("faults are honored only in the test-hooks build; paused answers once a write stopped", async () => {
  const plain = withFaults();
  const unhooked = serve(plain.projects);
  unhooked.post({ kind: "faults", id: 1, faults: { failWrites: "quota" } });
  unhooked.post({ kind: "project", id: 2, request: { type: "list" } });
  await unhooked.answered(2);
  expect((await plain.opened).storage.faults.failWrites).toBeNull();

  const hooked = withFaults();
  const scope = serve(hooked.projects, new MemoryAssetStore(), true);
  scope.post({
    kind: "project",
    id: 1,
    request: {
      type: "create",
      params: { name: "P", pageName: "Page", artboardName: "A", artboardSize: [10, 10] },
    },
  });
  await scope.answered(1);
  const answer = scope.posted[0];
  if (answer?.kind !== "project" || !answer.result.ok) throw new Error("not created");
  const { id } = answer.result.value as { id: string };
  const { fs, storage } = await hooked.opened;
  const before = fs.bytes(`projects/${id}/document.json`);

  scope.post({
    kind: "faults",
    id: 2,
    faults: { pauseBeforeMove: true, estimate: { usage: 9, quota: 10 } },
  });
  await scope.answered(2);
  expect(storage.faults.estimate).toEqual({ usage: 9, quota: 10 });
  scope.post({ kind: "paused", id: 3 });
  const bytes = encodeJson({ documentId: "doc-1", name: "Q", assets: [], artboard: null });
  scope.post({
    kind: "project",
    id: 4,
    request: { type: "save", id, saveSeq: 0, bytes, formatVersion: 1 },
  });
  await scope.answered(3);
  expect(scope.posted[2]).toEqual({ kind: "paused", id: 3 });
  expect(fs.bytes(`projects/${id}/document.json`)).toEqual(before);
  expect(fs.bytes(`projects/${id}/document.json.partial`)).toEqual(bytes);
});
