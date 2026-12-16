// Entry of the job worker (SPEC-AST-001 section 5; ADR-023): a second instance of the
// engine's WebAssembly module, which hashes, probes and decodes images, with the OPFS
// asset store.
import init, { decodeJob, importJob } from "#engine-wasm";

import { ASSETS_DIRECTORY, OpfsAssetStore } from "./jobs/opfs-store";
import { serveJobs } from "./jobs/serve";

/** The directory of the conformance run, removed after it. */
const SCRATCH_DIRECTORY = `${ASSETS_DIRECTORY}-conformance`;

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
      await init();
      return { importJob, decodeJob };
    },
    store: () => OpfsAssetStore.open(),
    scratchStore: async () => {
      await OpfsAssetStore.remove(SCRATCH_DIRECTORY);
      return {
        store: await OpfsAssetStore.open(SCRATCH_DIRECTORY),
        remove: () => OpfsAssetStore.remove(SCRATCH_DIRECTORY),
      };
    },
  },
);
