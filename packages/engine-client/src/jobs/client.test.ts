// The main thread's job host (SPEC-AST-001 section 5): requests are correlated with their
// replies by ID, import bytes are transferred, and a worker that fails answers every
// request, pending and later, with a failure rather than leaving it waiting.
import { expect, test } from "vitest";

import { JobHost, type JobWorker } from "./client";
import type { FromJobs, ToJobs } from "./messages";

class FakeWorker implements JobWorker {
  readonly posted: [ToJobs, Transferable[]][] = [];
  #message: (event: MessageEvent<FromJobs>) => void = () => undefined;
  #error: (event: ErrorEvent) => void = () => undefined;
  terminated = false;

  postMessage(message: ToJobs, transfer: Transferable[] = []): void {
    this.posted.push([message, transfer]);
  }

  addEventListener(type: "message", listener: (event: MessageEvent<FromJobs>) => void): void;
  addEventListener(type: "error", listener: (event: ErrorEvent) => void): void;
  addEventListener(
    type: "message" | "error",
    listener: ((event: MessageEvent<FromJobs>) => void) | ((event: ErrorEvent) => void),
  ): void {
    if (type === "message") this.#message = listener as (event: MessageEvent<FromJobs>) => void;
    else this.#error = listener as (event: ErrorEvent) => void;
  }

  terminate(): void {
    this.terminated = true;
  }

  answer(data: FromJobs): void {
    this.#message(new MessageEvent("message", { data }));
  }

  fail(): void {
    this.#error(new ErrorEvent("error", { message: "script failed", cancelable: true }));
  }
}

test("replies resolve their own requests, and import bytes are transferred", async () => {
  const worker = new FakeWorker();
  const host = new JobHost(() => worker);
  const bytes = new Uint8Array([1, 2]);
  const first = host.run({ type: "Job", job: { type: "ImportAsset", bytes, maxDimension: 8192 } });
  const second = host.list();
  expect(worker.posted.map(([message]) => message.id)).toEqual([1, 2]);
  expect(worker.posted[0]?.[1]).toEqual([bytes.buffer]);
  worker.answer({ kind: "list", id: 2, hashes: ["a"] });
  worker.answer({
    kind: "reply",
    id: 1,
    reply: { type: "Failed", error: { code: "asset.unsupported_format", severity: "error" } },
  });
  expect(await second).toEqual(["a"]);
  expect((await first).type).toBe("Failed");
});

test("a worker that fails answers pending and later requests with a failure", async () => {
  const worker = new FakeWorker();
  const host = new JobHost(() => worker);
  const pending = host.run({
    type: "Job",
    job: { type: "DecodeImage", hash: "a".repeat(64), maxDimension: 8192 },
  });
  worker.fail();
  const failed = await pending;
  expect(failed.type === "Failed" && failed.error).toMatchObject({
    code: "asset.storage_failed",
    debug: "script failed",
  });
  expect(await host.conformance()).toBe("script failed");
  host.terminate();
  expect(worker.terminated).toBe(true);
});

test("the worker starts with the first request, not before", async () => {
  let started = 0;
  const worker = new FakeWorker();
  const host = new JobHost(() => {
    started += 1;
    return worker;
  });
  expect(started).toBe(0);
  const hashes = host.list();
  void host.list();
  expect(started).toBe(1);
  worker.answer({ kind: "list", id: 1, hashes: [] });
  expect(await hashes).toEqual([]);
});

test("an encoding's pixels are transferred, and ending the worker answers what waits", async () => {
  // SPEC-EXP-001 FR-23, TR-5: the export's encode worker gets the pixels by transfer;
  // a cancelled export ends it, which answers its pending job as failed.
  const worker = new FakeWorker();
  const host = new JobHost(() => worker);
  const pixels = new Uint8Array(4);
  const pending = host.run({
    type: "Job",
    job: {
      type: "EncodeImage",
      width: 1,
      height: 1,
      pixels,
      format: "chromavel.export.png",
      options: {},
    },
  });
  expect(worker.posted[0]?.[1]).toEqual([pixels.buffer]);
  host.terminate();
  expect(worker.terminated).toBe(true);
  expect((await pending).type).toBe("Failed");
  expect((await host.run({ type: "Job", job: { type: "CheckAssets", hashes: [] } })).type).toBe(
    "Failed",
  );
});
