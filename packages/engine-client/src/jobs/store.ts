// Asset stores of the browser (SPEC-AST-001 FR-2, section 6): the TypeScript twin of the
// engine's `AssetStore` trait, asynchronous because OPFS is. Assets are named by the
// SHA-256 of their bytes as 64 lowercase hexadecimal characters (FR-1).

/** Bytes by asset hash. */
export interface AssetStore {
  /** Stores `bytes` under `hash`; a hash already stored keeps its one copy (FR-3). */
  put(hash: string, bytes: Uint8Array): Promise<void>;
  /** The bytes of `hash`, or `null` if they are not stored. */
  get(hash: string): Promise<Uint8Array | null>;
  contains(hash: string): Promise<boolean>;
  /** Removes `hash`; removing a missing hash does nothing. */
  delete(hash: string): Promise<void>;
  /** Stored hashes in ascending order. */
  list(): Promise<string[]>;
}

/** Whether `name` is an asset hash. */
export function isAssetHash(name: string): boolean {
  return /^[0-9a-f]{64}$/.test(name);
}

/** An in-memory store, for tests. */
export class MemoryAssetStore implements AssetStore {
  readonly #assets = new Map<string, Uint8Array>();

  put(hash: string, bytes: Uint8Array): Promise<void> {
    if (!this.#assets.has(hash)) this.#assets.set(hash, bytes.slice());
    return Promise.resolve();
  }

  get(hash: string): Promise<Uint8Array | null> {
    return Promise.resolve(this.#assets.get(hash)?.slice() ?? null);
  }

  contains(hash: string): Promise<boolean> {
    return Promise.resolve(this.#assets.has(hash));
  }

  delete(hash: string): Promise<void> {
    this.#assets.delete(hash);
    return Promise.resolve();
  }

  list(): Promise<string[]> {
    return Promise.resolve([...this.#assets.keys()].sort());
  }
}

function hash(byte: number): string {
  return byte.toString(16).padStart(2, "0").repeat(32);
}

function same(left: Uint8Array | null, right: readonly number[]): boolean {
  return left !== null && left.length === right.length && left.every((v, i) => v === right[i]);
}

/**
 * The store conformance cases of SPEC-AST-001 T-12, the same as the engine's
 * `assets::conformance::run`. `store` must start empty. Resolves with `null` when every
 * case passes, else with the name of the first case that fails.
 */
export async function storeConformance(store: AssetStore): Promise<string | null> {
  const first = [...new TextEncoder().encode("first")];
  const cases: [string, () => Promise<boolean>][] = [
    ["starts empty", async () => (await store.list()).length === 0],
    ["get of a missing hash", async () => (await store.get(hash(1))) === null],
    ["contains of a missing hash", async () => !(await store.contains(hash(1)))],
    [
      "get returns what was put",
      async () => {
        await store.put(hash(1), new Uint8Array(first));
        return same(await store.get(hash(1)), first);
      },
    ],
    ["contains after put", () => store.contains(hash(1))],
    [
      "put twice stores one copy",
      async () => {
        await store.put(hash(1), new Uint8Array(first));
        return (await store.list()).join() === hash(1);
      },
    ],
    [
      "list is in ascending order",
      async () => {
        await store.put(hash(3), new Uint8Array());
        await store.put(hash(2), new Uint8Array([0, 255, 7]));
        return (await store.list()).join() === [hash(1), hash(2), hash(3)].join();
      },
    ],
    ["empty bytes round-trip", async () => same(await store.get(hash(3)), [])],
    ["binary bytes round-trip", async () => same(await store.get(hash(2)), [0, 255, 7])],
    [
      "get after delete",
      async () => {
        await store.delete(hash(1));
        return (await store.get(hash(1))) === null;
      },
    ],
    ["contains after delete", async () => !(await store.contains(hash(1)))],
    [
      "delete of a missing hash",
      async () => {
        await store.delete(hash(1));
        return (await store.list()).join() === [hash(2), hash(3)].join();
      },
    ],
  ];
  for (const [name, check] of cases) {
    if (!(await check())) return name;
  }
  return null;
}
