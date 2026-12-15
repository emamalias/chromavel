// What a command sees when it runs or reports its state (SPEC-EDT-010 section 7).

import type { Services } from "../app/services";
import type { Scope } from "./registry";

export interface CommandContext {
  /** The screen the command runs on. */
  scope: Scope;
  services: Services;
  /** Opens a new design in the editor. */
  openNewDesign: () => void;
}
