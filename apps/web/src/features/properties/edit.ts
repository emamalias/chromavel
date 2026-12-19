// The edit protocol of the properties panel (SPEC-EDT-006 FR-17 – FR-19, FR-24, FR-27, FR-28):
// a typed value, a choice or a toggle is one `SetParam`; a continuous edit (a stepping burst,
// a scrub, a drag in a picker or on a slider) is one client interaction whose previews are
// `SetParam`s naming it, committed or cancelled at its end. A rejected command raises the
// error's toast and ends the edit; an interaction the engine ended ends it silently.
// The controls keep their draft while they edit; the panel keeps no copy of a value (TR-5).

import {
  type Command,
  type EngineClient,
  type EngineError,
  EngineRequestError,
  type ParamValue,
} from "@chromavel/engine-client";
import { TOAST_TIMEOUT_MS, toastQueue } from "@chromavel/ui";

import { errorMessage } from "../../i18n/messages";

/** Interaction IDs are chosen by the client; one is open at a time. */
let lastInteraction = 0;

function engineError(reason: unknown): EngineError | null {
  return reason instanceof EngineRequestError ? reason.error : null;
}

/** Raises the toast of a rejected command (FR-28). */
export function reportRejected(error: EngineError): void {
  toastQueue.add({ title: errorMessage(error) }, { timeout: TOAST_TIMEOUT_MS });
}

export interface ParamEdit {
  /** One `SetParam`: a typed value, a choice, a toggle, a color picked as one edit. */
  commit: (value: ParamValue) => void;
  /** Opens an interaction for a continuous edit. */
  begin: () => void;
  /** Replaces the open interaction's preview. */
  change: (value: ParamValue) => void;
  /** Commits or cancels the open interaction. */
  end: (cancelled: boolean) => void;
}

/** The edit functions for `param` of the selection, through `client`. */
export function paramEdit(client: EngineClient, param: string): ParamEdit {
  let open: number | null = null;

  const send = (command: Command, onError: (error: EngineError) => void) => {
    client.dispatch(command).catch((reason: unknown) => {
      const error = engineError(reason);
      if (error !== null) onError(error);
    });
  };

  return {
    commit: (value) => {
      send({ type: "SetParam", param, value }, reportRejected);
    },
    begin: () => {
      lastInteraction += 1;
      const interaction = lastInteraction;
      open = interaction;
      send({ type: "BeginInteraction", interaction }, (error) => {
        if (open === interaction) open = null;
        reportRejected(error);
      });
    },
    change: (value) => {
      const interaction = open;
      if (interaction === null) return;
      send({ type: "SetParam", param, value, interaction }, (error) => {
        if (open !== interaction) return;
        open = null;
        if (error.code === "session.no_interaction") return;
        reportRejected(error);
        client.dispatch({ type: "CancelInteraction", interaction }).catch(() => undefined);
      });
    },
    end: (cancelled) => {
      const interaction = open;
      if (interaction === null) return;
      open = null;
      send(
        cancelled
          ? { type: "CancelInteraction", interaction }
          : { type: "CommitInteraction", interaction },
        (error) => {
          if (error.code !== "session.no_interaction") reportRejected(error);
        },
      );
    },
  };
}
