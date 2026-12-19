// The editor's title (SPEC-EDT-009 FR-25, section 8): the page's level-1 heading, named by
// the design's name, holding a button "Rename design" that shows the name. Activating it,
// or `file.rename`, turns it into the text field "Design name" with the name selected;
// `Enter` or leaving the field sends `SetDocumentName`, `Escape` keeps the name, and a
// rejected name shows its message and keeps the field open.

import { EngineRequestError } from "@chromavel/engine-client";
import { Button, TextField } from "@chromavel/ui";
import { type RefObject, useId, useRef, useState } from "react";
import { useStore } from "zustand";

import { useServices } from "../app/services";
import { errorMessage, t } from "../i18n/messages";
import styles from "./Editor.module.css";

export interface DesignTitleProps {
  heading: RefObject<HTMLHeadingElement | null>;
  /** The document's name. */
  name: string;
  /** Whether the design can be renamed: an editable document is open. */
  editable: boolean;
  /** Sends `SetDocumentName`; rejects with the engine's error. */
  rename: (name: string) => Promise<unknown>;
}

export function DesignTitle({ heading, name, editable, rename }: DesignTitleProps) {
  const { ui } = useServices();
  const editing = useStore(ui, (state) => state.renamingDesign) && editable;
  const close = (refocus: boolean) => {
    ui.getState().setRenamingDesign(false);
    if (refocus) requestAnimationFrame(() => heading.current?.querySelector("button")?.focus());
  };
  return (
    <h1 ref={heading} tabIndex={-1} aria-label={name} className={styles.title}>
      {editing ? (
        <TitleField name={name} rename={rename} onClose={close} />
      ) : editable ? (
        <Button
          variant="quiet"
          aria-label={t("editor.title.rename")}
          onPress={() => {
            ui.getState().setRenamingDesign(true);
          }}
        >
          {name}
        </Button>
      ) : (
        <span className={styles.titleText}>{name}</span>
      )}
    </h1>
  );
}

function TitleField({
  name,
  rename,
  onClose,
}: {
  name: string;
  rename: (name: string) => Promise<unknown>;
  onClose: (refocus: boolean) => void;
}) {
  const { ui } = useServices();
  const [draft, setDraft] = useState(name);
  const [error, setError] = useState<string | null>(null);
  const message = useId();
  /** A commit in flight, so that the blur of `Enter`'s refocus does not send twice. */
  const busy = useRef(false);
  const commit = (refocus: boolean) => {
    if (busy.current) return;
    if (draft === name) {
      onClose(refocus);
      return;
    }
    busy.current = true;
    rename(draft).then(
      () => {
        busy.current = false;
        ui.getState().announce("renamed", { name: draft.trim() });
        onClose(refocus);
      },
      (reason: unknown) => {
        busy.current = false;
        setError(
          reason instanceof EngineRequestError
            ? errorMessage(reason.error)
            : t("error.generic", { code: "unknown" }),
        );
      },
    );
  };
  return (
    <span className={styles.titleField}>
      <TextField
        label={t("editor.title.field")}
        hideLabel
        compact
        // The user asked to rename, so focus moves into the field (FR-25).
        // eslint-disable-next-line jsx-a11y/no-autofocus
        autoFocus
        value={draft}
        isInvalid={error !== null}
        {...(error !== null && { "aria-describedby": message })}
        onChange={(value) => {
          setDraft(value);
          setError(null);
        }}
        onFocus={(event) => {
          event.target.select();
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") commit(true);
          if (event.key === "Escape") onClose(true);
        }}
        onBlur={() => {
          // A rejected name keeps the field open until it is corrected or abandoned.
          if (error === null) commit(false);
        }}
      />
      {error !== null && (
        <span id={message} role="alert" className={styles.titleError}>
          {error}
        </span>
      )}
    </span>
  );
}
