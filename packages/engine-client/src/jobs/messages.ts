// Messages between the main thread and the job worker (SPEC-AST-001 section 5; ADR-023):
// the engine's host requests, and two store operations for tests and the document
// information view; and the project storage of SPEC-EDT-009.

import type { HostReply, HostRequest } from "../generated/protocol";
import type { ProjectFaults, ProjectRequest, ProjectResult } from "../projects/messages";

export type ToJobs =
  | { kind: "request"; id: number; request: HostRequest }
  /** The stored hashes, in ascending order. */
  | { kind: "list"; id: number }
  /** Runs the store conformance cases (T-12) on a scratch store of the same kind. */
  | { kind: "conformance"; id: number }
  /** A project storage request (SPEC-EDT-009 section 6), served before queued jobs (FR-9). */
  | { kind: "project"; id: number; request: ProjectRequest }
  /** Test hooks only: sets the injected faults; answered at once, outside the queue. */
  | { kind: "faults"; id: number; faults: ProjectFaults }
  /** Test hooks only: answered once a write stopped by `pauseBeforeMove` has flushed its partial file. */
  | { kind: "paused"; id: number };

export type FromJobs =
  | { kind: "reply"; id: number; reply: HostReply }
  | { kind: "list"; id: number; hashes: string[] }
  /** `failure` is the first failing case, `null` when all pass. */
  | { kind: "conformance"; id: number; failure: string | null }
  | { kind: "project"; id: number; result: ProjectResult }
  | { kind: "faults"; id: number }
  | { kind: "paused"; id: number };
