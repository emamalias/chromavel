// The generated bridge types (SPEC-ENG-003 FR-7, ADR-022) describe the wire format
// and let the client narrow results without casts (TR-4). Type errors here fail `tsc`.
import { expect, test } from "vitest";

import { type FromEngine, PROTOCOL_VERSION, type ToEngine } from "./generated/protocol";

/** Messages exactly as the engine sends them (shape checked in Rust by T-1). */
const replies: FromEngine[] = [
  {
    kind: "result",
    id: 1,
    ok: true,
    value: {
      type: "EngineInfo",
      version: "0.1.0",
      buildHash: "unknown",
      protocol: 1,
      graphicsBackend: "none",
    },
  },
  {
    kind: "result",
    id: 3,
    ok: true,
    value: { type: "CommandOutcome", created: ["0000000000000000000000000000001f"] },
  },
  {
    kind: "result",
    id: 2,
    ok: false,
    error: { code: "bridge.unknown_command", severity: "error" },
  },
];

test("the protocol version matches the engine", () => {
  expect(PROTOCOL_VERSION).toBe(1);
});

test("a result narrows to its value or its error on `ok`, and the value on `type`", () => {
  const seen = replies.map((reply) => {
    if (reply.kind !== "result") return null;
    if (!reply.ok) return reply.error.code;
    const value = reply.value;
    if (value.type === "CommandOutcome") return value.created[0];
    return value.type === "EngineInfo" ? value.version : value.type;
  });
  expect(seen).toEqual(["0.1.0", "0000000000000000000000000000001f", "bridge.unknown_command"]);
});

test("an init message type-checks with the generated config", () => {
  const init: ToEngine = {
    kind: "init",
    protocol: PROTOCOL_VERSION,
    config: { locale: "en", debug: false, readOnly: false },
  };
  expect(init.kind).toBe("init");
});
