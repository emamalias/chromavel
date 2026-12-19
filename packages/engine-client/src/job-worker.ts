// Entry of the job worker (SPEC-AST-001 section 5; ADR-023): a second instance of the
// engine's WebAssembly module, which hashes, probes and decodes images, with the OPFS
// asset store; and the project storage of SPEC-EDT-009 (OPFS and the IndexedDB index). The
// same script is an export's encode worker (SPEC-EXP-001 FR-23), which loads the module only.
import init, * as wasm from "#engine-wasm";

import { ASSETS_DIRECTORY, OpfsAssetStore } from "./jobs/opfs-store";
import { serveJobs } from "./jobs/serve";
import { ProjectIndex } from "./projects/index-db";
import { MAX_PROJECT_FILE, wasmProjectModule } from "./projects/serve";
import { type DirectoryEntry, ProjectFiles } from "./projects/store";

/** The directory of the conformance run, removed after it. */
const SCRATCH_DIRECTORY = `${ASSETS_DIRECTORY}-conformance`;

let loaded: Promise<unknown> | undefined;
const ready = (): Promise<unknown> => (loaded ??= init());

serveJobs(
  {
    postMessage: (message, transfer = []) => {
      self.postMessage(message, { transfer });
    },
    addEventListener: (type, listener) => {
      self.addEventListener(type, listener);
    },
  },
  {
    module: async () => {
      await ready();
      return { importJob: wasm.importJob, decodeJob: wasm.decodeJob, encodeJob: wasm.encodeJob };
    },
    store: () => OpfsAssetStore.open(),
    scratchStore: async () => {
      await OpfsAssetStore.remove(SCRATCH_DIRECTORY);
      return {
        store: await OpfsAssetStore.open(SCRATCH_DIRECTORY),
        remove: () => OpfsAssetStore.remove(SCRATCH_DIRECTORY),
      };
    },
    projects: async (faults) => {
      await ready();
      const root = await navigator.storage.getDirectory();
      const index = await ProjectIndex.open(indexedDB);
      const assets = await root.getDirectoryHandle(ASSETS_DIRECTORY, { create: true });
      // The browser's handles have every member `DirectoryEntry` names; TypeScript's DOM
      // library lacks `values()` and `createSyncAccessHandle()`.
      const entry = (handle: FileSystemDirectoryHandle): DirectoryEntry =>
        handle as unknown as DirectoryEntry;
      return {
        module: wasmProjectModule(wasm),
        files: new ProjectFiles(entry(root), faults),
        index,
        assets: OpfsAssetStore.over(assets),
        assetsDirectory: entry(assets),
        faults,
        estimate: async () => {
          const estimate = await navigator.storage.estimate();
          return {
            usage: estimate.usage ?? 0,
            quota: estimate.quota ?? 0,
            persisted: await navigator.storage.persisted(),
          };
        },
        now: () => new Date(),
        uuid: () => crypto.randomUUID(),
        maxProjectFile: MAX_PROJECT_FILE,
      };
    },
    // The fault injection of SPEC-EDT-009 section 7 exists in the test-hooks build only.
    testHooks: (import.meta as { env?: { MODE?: string } }).env?.MODE === "test-hooks",
  },
);
