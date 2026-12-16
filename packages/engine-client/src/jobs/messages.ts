// Messages between the main thread and the job worker (SPEC-AST-001 section 5; ADR-023):
// the engine's host requests, and two store operations for tests and the document
// information view.

import type { HostReply, HostRequest } from "../generated/protocol";

export type ToJobs =
  | { kind: "request"; id: number; request: HostRequest }
  /** The stored hashes, in ascending order. */
  | { kind: "list"; id: number }
  /** Runs the store conformance cases (T-12) on a scratch store of the same kind. */
  | { kind: "conformance"; id: number };

export type FromJobs =
  | { kind: "reply"; id: number; reply: HostReply }
  | { kind: "list"; id: number; hashes: string[] }
  /** `failure` is the first failing case, `null` when all pass. */
  | { kind: "conformance"; id: number; failure: string | null };
