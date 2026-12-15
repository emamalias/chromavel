// `/dev/recovery` (SPEC-EDT-010 FR-5): throws while rendering, so that browser tests reach
// the recovery screen through the router's error component, as a real render error does.

export function RecoveryRoute(): never {
  throw new Error("A deliberate render error from /dev/recovery");
}
