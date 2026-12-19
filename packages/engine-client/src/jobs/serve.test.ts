// The job worker's logic (SPEC-AST-001 section 5) with a fake module and the in-memory
// store: imports put their bytes, decodes read them, failures are replies with codes,
// pixels are transferred, and messages are answered in order. The real module runs in
// the browser end-to-end tests.
import { expect, test } from "vitest";

import type { HostReply } from "../generated/protocol";
import type { FromJobs, ToJobs } from "./messages";
import { type JobModule, type JobScope, serveJobs } from "./serve";
import { type AssetStore, MemoryAssetStore } from "./store";

const HASH = "cd".repeat(32);

function image(): Extract<HostReply, { type: "Decoded" }>["image"] {
  return { width: 1, height: 1, levels: 1, pixels: new Uint8Array([1, 2, 3, 4]) };
}

const module: JobModule = {
  importJob: (bytes) =>
    bytes.length === 0
      ? { type: "Failed", error: { code: "asset.unsupported_format", severity: "error" } }
      : {
          type: "Imported",
          asset: {
            hash: HASH,
            mediaType: "image/png",
            byteLength: bytes.length,
            image: {
              width: 1,
              height: 1,
              has_alpha: true,
              orientation: 1,
              has_color_profile: false,
            },
            animated: false,
            cmyk: false,
          },
          image: image(),
        },
  decodeJob: (hash, bytes) =>
    bytes[0] === 9 && hash === HASH
      ? { type: "Decoded", image: image() }
      : { type: "Failed", error: { code: "asset.decode_failed", severity: "error" } },
  encodeJob: (width, height, pixels, format) => {
    if (format === "throws") throw new Error("trap");
    return format === "chromavel.export.png"
      ? { type: "Encoded", bytes: new Uint8Array([width, height, pixels.length]) }
      : { type: "Failed", error: { code: "export.encode_failed", severity: "error" } };
  },
};

class FakeScope implements JobScope {
  readonly posted: [FromJobs, Transferable[]][] = [];
  #listener: (event: MessageEvent<ToJobs>) => void = () => undefined;

  postMessage(message: FromJobs, transfer: Transferable[] = []): void {
    this.posted.push([message, transfer]);
  }

  addEventListener(_type: "message", listener: (event: MessageEvent<ToJobs>) => void): void {
    this.#listener = listener;
  }

  async deliver(data: ToJobs): Promise<FromJobs> {
    const before = this.posted.length;
    this.#listener(new MessageEvent("message", { data }));
    while (this.posted.length === before) await new Promise((resolve) => setTimeout(resolve, 0));
    const last = this.posted.at(-1);
    if (last === undefined) throw new Error("no answer");
    return last[0];
  }
}

function serve(store: AssetStore = new MemoryAssetStore()) {
  const scope = new FakeScope();
  serveJobs(scope, {
    module: () => Promise.resolve(module),
    store: () => Promise.resolve(store),
    scratchStore: () =>
      Promise.resolve({ store: new MemoryAssetStore(), remove: () => Promise.resolve() }),
  });
  return { scope, store };
}

function reply(answer: FromJobs): HostReply {
  if (answer.kind !== "reply") throw new Error(`unexpected ${answer.kind}`);
  return answer.reply;
}

test("an import puts its bytes under the hash and transfers the pixels", async () => {
  const { scope, store } = serve();
  const answer = await scope.deliver({
    kind: "request",
    id: 1,
    request: {
      type: "Job",
      job: { type: "ImportAsset", bytes: new Uint8Array([9]), maxDimension: 8192 },
    },
  });
  expect(reply(answer).type).toBe("Imported");
  expect(await store.get(HASH)).toEqual(new Uint8Array([9]));
  const [, transfer] = scope.posted.at(-1) ?? [];
  expect(transfer).toHaveLength(1);
  expect(await scope.deliver({ kind: "list", id: 2 })).toEqual({
    kind: "list",
    id: 2,
    hashes: [HASH],
  });

  const decoded = await scope.deliver({
    kind: "request",
    id: 3,
    request: { type: "Job", job: { type: "DecodeImage", hash: HASH, maxDimension: 8192 } },
  });
  expect(reply(decoded).type).toBe("Decoded");
});

test("failures are replies: unsupported bytes, a missing asset, a failing store", async () => {
  const { scope } = serve();
  const unsupported = reply(
    await scope.deliver({
      kind: "request",
      id: 1,
      request: {
        type: "Job",
        job: { type: "ImportAsset", bytes: new Uint8Array(), maxDimension: 8192 },
      },
    }),
  );
  expect(unsupported.type === "Failed" && unsupported.error.code).toBe("asset.unsupported_format");
  const missing = reply(
    await scope.deliver({
      kind: "request",
      id: 2,
      request: { type: "Job", job: { type: "DecodeImage", hash: HASH, maxDimension: 8192 } },
    }),
  );
  expect(missing.type === "Failed" && missing.error).toMatchObject({
    code: "asset.missing",
    params: { hash: HASH },
  });

  const full = new MemoryAssetStore();
  full.put = () => Promise.reject(new DOMException("quota", "QuotaExceededError"));
  const quota = reply(
    await serve(full).scope.deliver({
      kind: "request",
      id: 3,
      request: {
        type: "Job",
        job: { type: "ImportAsset", bytes: new Uint8Array([9]), maxDimension: 8192 },
      },
    }),
  );
  expect(quota.type === "Failed" && quota.error.code).toBe("asset.storage_failed");
});

test("a module that does not load fails every job", async () => {
  const scope = new FakeScope();
  serveJobs(scope, {
    module: () => Promise.reject(new Error("no wasm")),
    store: () => Promise.resolve(new MemoryAssetStore()),
    scratchStore: () => Promise.reject(new Error("no store")),
  });
  const answer = reply(
    await scope.deliver({
      kind: "request",
      id: 1,
      request: { type: "Job", job: { type: "DecodeImage", hash: HASH, maxDimension: 8192 } },
    }),
  );
  expect(answer.type === "Failed" && answer.error.code).toBe("asset.storage_failed");
  expect(await scope.deliver({ kind: "conformance", id: 2 })).toEqual({
    kind: "conformance",
    id: 2,
    failure: "Error: no store",
  });
});

test("the conformance run uses the scratch store", async () => {
  const { scope } = serve();
  expect(await scope.deliver({ kind: "conformance", id: 1 })).toEqual({
    kind: "conformance",
    id: 1,
    failure: null,
  });
});

test("the module loads with the first job and the store with the first message", async () => {
  const scope = new FakeScope();
  const loaded: string[] = [];
  serveJobs(scope, {
    module: () => {
      loaded.push("module");
      return Promise.resolve(module);
    },
    store: () => {
      loaded.push("store");
      return Promise.resolve(new MemoryAssetStore());
    },
    scratchStore: () =>
      Promise.resolve({ store: new MemoryAssetStore(), remove: () => Promise.resolve() }),
  });
  expect(loaded).toEqual([]);
  await scope.deliver({ kind: "list", id: 1 });
  expect(loaded).toEqual(["store"]);
  await scope.deliver({
    kind: "request",
    id: 2,
    request: { type: "Job", job: { type: "DecodeImage", hash: "a".repeat(64), maxDimension: 8 } },
  });
  expect(loaded).toEqual(["store", "module"]);
});

test("an asset check answers with the stored hashes (SPEC-EDT-008 FR-11)", async () => {
  const store = new MemoryAssetStore();
  await store.put(HASH, new Uint8Array([9]));
  const { scope } = serve(store);
  const missing = "ef".repeat(32);
  const answer = await scope.deliver({
    kind: "request",
    id: 1,
    request: { type: "Job", job: { type: "CheckAssets", hashes: [missing, HASH] } },
  });
  expect(reply(answer)).toEqual({ type: "AssetsChecked", present: [HASH] });

  const failing: AssetStore = {
    put: () => Promise.resolve(),
    get: () => Promise.resolve(null),
    contains: () => Promise.reject(new Error("no storage")),
    delete: () => Promise.resolve(),
    list: () => Promise.resolve([]),
  };
  const broken = serve(failing).scope;
  const failed = await broken.deliver({
    kind: "request",
    id: 2,
    request: { type: "Job", job: { type: "CheckAssets", hashes: [HASH] } },
  });
  expect(reply(failed)).toMatchObject({
    type: "Failed",
    error: { code: "asset.storage_failed" },
  });
});

test("an encoding opens no store and transfers the file (SPEC-EXP-001 FR-23)", async () => {
  const scope = new FakeScope();
  let opened = false;
  serveJobs(scope, {
    module: () => Promise.resolve(module),
    store: () => {
      opened = true;
      return Promise.reject(new Error("no store in an encode worker"));
    },
    scratchStore: () => Promise.reject(new Error("unused")),
  });
  const encode = (id: number, format: string) =>
    scope.deliver({
      kind: "request",
      id,
      request: {
        type: "Job",
        job: {
          type: "EncodeImage",
          width: 2,
          height: 1,
          pixels: new Uint8Array(8),
          format,
          options: {},
        },
      },
    });
  expect(reply(await encode(1, "chromavel.export.png"))).toEqual({
    type: "Encoded",
    bytes: new Uint8Array([2, 1, 8]),
  });
  const [, transfer] = scope.posted.at(-1) ?? [];
  expect(transfer).toHaveLength(1);
  expect(reply(await encode(2, "chromavel.export.gif"))).toMatchObject({
    type: "Failed",
    error: { code: "export.encode_failed" },
  });
  expect(reply(await encode(3, "throws"))).toMatchObject({
    type: "Failed",
    error: { code: "export.encode_failed" },
  });
  expect(opened).toBe(false);
});
