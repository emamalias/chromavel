// SPEC-EDT-009 T-9, the page's side: `ProjectsClient` answers with the worker's values,
// rejects with `ProjectRequestError`, transfers the buffers it is given, and posts
// `changed` after every write, which listeners here and in other tabs receive (FR-10).
import { expect, test } from "vitest";

import {
  type ChangeChannel,
  type ProjectJobs,
  ProjectRequestError,
  ProjectsClient,
} from "./client";
import type { ProjectRequest, ProjectResult } from "./messages";

class FakeJobs implements ProjectJobs {
  readonly requests: [ProjectRequest, Transferable[]][] = [];
  answer: (request: ProjectRequest) => ProjectResult = (request) => ({
    ok: true,
    value: request.type === "create" || request.type === "duplicate" ? { id: "new-id" } : null,
  });
  faultsSet: unknown[] = [];

  project(request: ProjectRequest, transfer: Transferable[] = []): Promise<ProjectResult> {
    this.requests.push([request, transfer]);
    return Promise.resolve(this.answer(request));
  }

  faults(faults: unknown): Promise<void> {
    this.faultsSet.push(faults);
    return Promise.resolve();
  }

  paused(): Promise<void> {
    return Promise.resolve();
  }
}

class FakeChannel implements ChangeChannel {
  readonly sent: unknown[] = [];
  closed = false;
  #listener: (event: MessageEvent) => void = () => undefined;

  postMessage(message: unknown): void {
    this.sent.push(message);
  }

  addEventListener(_type: "message", listener: (event: MessageEvent) => void): void {
    this.#listener = listener;
  }

  /** A message from another tab. */
  receive(data: unknown): void {
    this.#listener(new MessageEvent("message", { data }));
  }

  close(): void {
    this.closed = true;
  }
}

function setup(): {
  jobs: FakeJobs;
  channel: FakeChannel;
  client: ProjectsClient;
  changed: string[];
} {
  const jobs = new FakeJobs();
  const channel = new FakeChannel();
  const client = new ProjectsClient(jobs, channel);
  const changed: string[] = [];
  client.onChanged((id) => changed.push(id));
  return { jobs, channel, client, changed };
}

test("writes post changed for their project, here and to other tabs", async () => {
  const { client, channel, changed } = setup();
  const params = {
    name: "P",
    pageName: "Page",
    artboardName: "A",
    artboardSize: [1, 1] as [number, number],
  };
  await client.create(params);
  await client.save("p1", 0, new Uint8Array([1]), 1);
  await client.setThumbnail("p1", new Uint8Array([2]));
  await client.rename("p2", "Name");
  await client.duplicate("p3", "Copy");
  await client.delete("p4");
  expect(changed).toEqual(["new-id", "p1", "p1", "p2", "new-id", "p4"]);
  expect(channel.sent).toEqual(changed.map((id) => ({ type: "changed", id })));
});

test("reads post nothing", async () => {
  const { client, channel } = setup();
  await client.list();
  await client.get("p1");
  await client.read("p1");
  await client.raw("p1");
  await client.estimate();
  await client.collect();
  await client.pack("p1");
  expect(channel.sent).toEqual([]);
});

test("an import posts changed for the new project", async () => {
  const { client, jobs, changed } = setup();
  jobs.answer = () => ({ ok: true, value: { record: { id: "imported" }, report: {} } });
  await client.import("file.chromavel", new Uint8Array([1]));
  expect(changed).toEqual(["imported"]);
});

test("changed messages from other tabs reach the listeners; others are ignored", () => {
  const { channel, client, changed } = setup();
  channel.receive({ type: "changed", id: "elsewhere" });
  channel.receive({ type: "release", id: "x" });
  channel.receive("garbage");
  expect(changed).toEqual(["elsewhere"]);
  const unsubscribe = client.onChanged(() => undefined);
  unsubscribe();
  client.close();
  expect(channel.closed).toBe(true);
});

test("a failure rejects with ProjectRequestError and posts nothing", async () => {
  const { client, jobs, channel } = setup();
  jobs.answer = () => ({
    ok: false,
    error: { code: "project.conflict", params: { saveSeq: 3 }, debug: "saveSeq 3" },
  });
  const failure = await client
    .save("p1", 2, new Uint8Array([1]), 1)
    .catch((reason: unknown) => reason);
  expect(failure).toBeInstanceOf(ProjectRequestError);
  expect(failure).toMatchObject({
    code: "project.conflict",
    params: { saveSeq: 3 },
    debug: "saveSeq 3",
  });
  expect(channel.sent).toEqual([]);
});

test("the buffers of save, setThumbnail, pack and import are transferred", async () => {
  const { client, jobs } = setup();
  jobs.answer = () => ({ ok: true, value: { record: { id: "x" }, report: {} } });
  const buffers = [1, 2, 3, 4].map((n) => new Uint8Array([n]));
  const [save, png, held, file] = buffers as [Uint8Array, Uint8Array, Uint8Array, Uint8Array];
  await client.save("p", 0, save, 1);
  await client.setThumbnail("p", png);
  await client.pack("p", { bytes: held, formatVersion: 1 });
  await client.import("f", file);
  expect(jobs.requests.map(([, transfer]) => transfer)).toEqual(
    buffers.map((bytes) => [bytes.buffer]),
  );
  expect(jobs.requests[2]?.[0]).toEqual({ type: "pack", id: "p", bytes: held, formatVersion: 1 });
});

test("collect passes the time of the test hooks; faults go to the worker", async () => {
  const { client, jobs } = setup();
  await client.collect("2026-12-20T10:00:00Z");
  expect(jobs.requests[0]?.[0]).toEqual({ type: "collect", now: "2026-12-20T10:00:00Z" });
  await client.injectFaults({ failWrites: "io" });
  expect(jobs.faultsSet).toEqual([{ failWrites: "io" }]);
});
