// The job worker's logic (SPEC-AST-001 section 5, "Jobs"; ADR-023), apart from the worker
// global so that it can be tested with a fake module and an in-memory store. Hashing,
// probing and decoding are the engine's Rust functions (`importJob`, `decodeJob` of
// `chromavel-wasm`); this file does the store I/O around them.

import type { EngineError, HostReply, HostRequest } from "../generated/protocol";
import type { FromJobs, ToJobs } from "./messages";
import { type AssetStore, storeConformance } from "./store";

/** The parts of the WebAssembly module the job worker uses. */
export interface JobModule {
  importJob(bytes: Uint8Array, maxDimension: number): HostReply;
  decodeJob(hash: string, bytes: Uint8Array, maxDimension: number): HostReply;
}

export interface JobScope {
  postMessage(message: FromJobs, transfer?: Transferable[]): void;
  addEventListener(type: "message", listener: (event: MessageEvent<ToJobs>) => void): void;
}

export interface JobServices {
  /** Loads the module; a rejection fails every job. */
  module(): Promise<JobModule>;
  /** Opens the store; a rejection fails every job with `asset.storage_failed`. */
  store(): Promise<AssetStore>;
  /** A fresh, empty store of the same kind for the conformance run, and its removal. */
  scratchStore(): Promise<{ store: AssetStore; remove(): Promise<void> }>;
}

function failed(code: string, debug: string, params?: EngineError["params"]): HostReply {
  return { type: "Failed", error: { code, severity: "error", debug, ...(params && { params }) } };
}

function describe(reason: unknown): string {
  return reason instanceof Error ? `${reason.name}: ${reason.message}` : String(reason);
}

/** Performs one host request. */
export async function performRequest(
  request: HostRequest,
  module: JobModule,
  store: AssetStore,
): Promise<HostReply> {
  if (request.type !== "Job") return failed("bridge.malformed_message", "not a job");
  const { job } = request;
  switch (job.type) {
    case "ImportAsset": {
      const reply = module.importJob(job.bytes, job.maxDimension);
      if (reply.type !== "Imported") return reply;
      try {
        await store.put(reply.asset.hash, job.bytes);
      } catch (reason) {
        return failed("asset.storage_failed", describe(reason));
      }
      return reply;
    }
    case "DecodeImage": {
      let bytes: Uint8Array | null;
      try {
        bytes = await store.get(job.hash);
      } catch (reason) {
        return failed("asset.storage_failed", describe(reason));
      }
      if (bytes === null) {
        return failed("asset.missing", "not in the asset store", { hash: job.hash });
      }
      return module.decodeJob(job.hash, bytes, job.maxDimension);
    }
    case "CheckAssets": {
      // SPEC-EDT-008 FR-11: which of a pasted fragment's images the store holds.
      const present: string[] = [];
      try {
        for (const hash of job.hashes) if (await store.contains(hash)) present.push(hash);
      } catch (reason) {
        return failed("asset.storage_failed", describe(reason));
      }
      return { type: "AssetsChecked", present };
    }
  }
}

/** Buffers of `reply` that can be transferred rather than copied. */
function transferables(reply: HostReply): Transferable[] {
  return reply.type === "Imported" || reply.type === "Decoded" ? [reply.image.pixels.buffer] : [];
}

/**
 * Answers each message of `scope`, one at a time, in arrival order. The module and the
 * store load with the first message that needs them, so an idle worker holds neither.
 */
export function serveJobs(scope: JobScope, services: JobServices): void {
  let module: Promise<JobModule> | undefined;
  let store: Promise<AssetStore> | undefined;
  const loadModule = (): Promise<JobModule> => (module ??= services.module());
  const loadStore = (): Promise<AssetStore> => (store ??= services.store());
  let queue = Promise.resolve();

  async function handle(message: ToJobs): Promise<void> {
    switch (message.kind) {
      case "request": {
        let reply: HostReply;
        try {
          reply = await performRequest(message.request, await loadModule(), await loadStore());
        } catch (reason) {
          reply = failed("asset.storage_failed", `the job worker failed: ${describe(reason)}`);
        }
        scope.postMessage({ kind: "reply", id: message.id, reply }, transferables(reply));
        return;
      }
      case "list": {
        const hashes = await loadStore()
          .then((opened) => opened.list())
          .catch(() => []);
        scope.postMessage({ kind: "list", id: message.id, hashes });
        return;
      }
      case "conformance": {
        let failure: string | null;
        try {
          const scratch = await services.scratchStore();
          failure = await storeConformance(scratch.store);
          await scratch.remove();
        } catch (reason) {
          failure = describe(reason);
        }
        scope.postMessage({ kind: "conformance", id: message.id, failure });
        return;
      }
    }
  }

  scope.addEventListener("message", (event) => {
    const message = event.data;
    queue = queue.then(() => handle(message));
  });
}
