// What a command sees when it runs or reports its state (SPEC-EDT-010 section 7).

import type { Services } from "../app/services";
import type { Scope } from "./registry";

export interface CommandContext {
  /** The screen the command runs on. */
  scope: Scope;
  services: Services;
  /** Stores a new design of the default size and opens it in the editor (SPEC-EDT-009 step 7). */
  openNewDesign: () => void;
  /** Leaves the editor for the home screen (SPEC-EDT-009 FR-26, FR-68). */
  goHome: () => void;
}
