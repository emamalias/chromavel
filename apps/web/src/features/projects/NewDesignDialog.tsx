// The dialog "New design" (SPEC-EDT-009 FR-63 – FR-67): a name, the size presets of the
// data file grouped by category, the custom width and height, "From image…", "Create" and
// "Cancel". It stores the project and hands its ID to `onCreated`; the screen opens it.

import {
  Button,
  Dialog,
  DialogActions,
  ListBox,
  ListBoxItem,
  ListBoxSection,
  Modal,
  NumberField,
  TextField,
} from "@chromavel/ui";
import { useNavigate } from "@tanstack/react-router";
import { type SyntheticEvent, useState } from "react";
import { useStore } from "zustand";

import { useServices } from "../../app/services";
import {
  createDesign,
  handOverImage,
  ImageReadError,
  type JobRunner,
  nameFromFile,
  type PresetCatalog,
  PRESETS,
  readImage,
  sizeForImage,
  validSide,
} from "../../editor/new-design";
import { failureMessage, IMAGE_TYPES } from "../../editor/place-images";
import { leaveCurrentSession } from "../../editor/project-session";
import { errorMessage, messageOr, projectErrorMessage, t } from "../../i18n/messages";
import styles from "./Home.module.css";
import { validName } from "./home-actions";

/** The option of a size typed by the user (FR-65). */
const CUSTOM = "custom";

/** Opens the browser's picker for one image; `null` when none was chosen. */
export function chooseImage(): Promise<File | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = IMAGE_TYPES;
    input.addEventListener("change", () => {
      resolve(input.files?.[0] ?? null);
    });
    input.click();
  });
}

export interface NewDesignDialogProps {
  projects: Parameters<typeof createDesign>[0];
  /** The job worker's runner, for "From image…". */
  run: JobRunner | null;
  close: () => void;
  /** The new project is stored. */
  onCreated: (projectId: string) => void;
  /** The presets; the data file's by default (tests add their own). */
  presets?: PresetCatalog;
  /** The image picker; the browser's by default. */
  pickImage?: () => Promise<File | null>;
}

function sizeText(width: number, height: number): string {
  const number = new Intl.NumberFormat();
  return t("newDesign.size", { width: number.format(width), height: number.format(height) });
}

function codeOf(reason: unknown): string {
  return reason instanceof Error && "code" in reason && typeof reason.code === "string"
    ? reason.code
    : "project.storage_failed";
}

export function NewDesignDialog({
  projects,
  run,
  close,
  onCreated,
  presets = PRESETS,
  pickImage = chooseImage,
}: NewDesignDialogProps) {
  const initial = presets.presets.find((preset) => preset.id === presets.default);
  const [name, setName] = useState(t("editor.untitled"));
  const [selected, setSelected] = useState(initial?.id ?? CUSTOM);
  const [width, setWidth] = useState<number | null>(initial?.width ?? null);
  const [height, setHeight] = useState<number | null>(initial?.height ?? null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const nameValid = validName(name) !== null;
  const sizeValid = validSide(width) && validSide(height);

  const create = (
    designName: string,
    size: [number, number],
    image?: { bytes: Uint8Array; name: string },
  ) => {
    setPending(true);
    setError(null);
    createDesign(projects, { name: designName, size }).then(
      (projectId) => {
        if (image !== undefined) handOverImage(projectId, image);
        onCreated(projectId);
      },
      (reason: unknown) => {
        setPending(false);
        setError(projectErrorMessage(codeOf(reason)));
      },
    );
  };

  const submit = (event?: SyntheticEvent) => {
    event?.preventDefault();
    const designName = validName(name);
    if (pending || designName === null || !validSide(width) || !validSide(height)) return;
    create(designName, [width, height]);
  };

  const fromImage = () => {
    void pickImage().then((file) => {
      if (file === null) return;
      setPending(true);
      setError(null);
      readImage(run, file).then(
        (image) => {
          // The field's value, unless it is still the default (FR-67).
          const typed = validName(name);
          const designName =
            typed === null || typed === t("editor.untitled")
              ? (validName(nameFromFile(image.name)) ?? t("editor.untitled"))
              : typed;
          create(designName, sizeForImage(image.width, image.height), {
            bytes: image.bytes,
            name: image.name,
          });
        },
        (reason: unknown) => {
          setPending(false);
          setError(failureMessage(reason instanceof ImageReadError ? reason.code : "", file.name));
        },
      );
    });
  };

  const choose = (key: string) => {
    setSelected(key);
    const preset = presets.presets.find((candidate) => candidate.id === key);
    if (preset === undefined) return;
    setWidth(preset.width);
    setHeight(preset.height);
  };

  const sideField = (
    label: string,
    value: number | null,
    setValue: (next: number | null) => void,
  ) => (
    <NumberField
      label={label}
      value={value}
      unit=" px"
      isDisabled={pending}
      isInvalid={!validSide(value)}
      errorMessage={t("newDesign.invalidSize")}
      onInvalid={() => {
        // Text that is not a number leaves the field empty and invalid.
        setSelected(CUSTOM);
        setValue(null);
      }}
      onChange={(next) => {
        setSelected(CUSTOM);
        setValue(next);
      }}
    />
  );

  return (
    <Modal
      isOpen
      isDismissable={!pending}
      isKeyboardDismissDisabled={pending}
      onOpenChange={(isOpen) => {
        if (!isOpen) close();
      }}
    >
      <Dialog title={t("newDesign.title")}>
        <form onSubmit={submit} className={styles.form}>
          <TextField
            label={t("newDesign.name")}
            // The user asked for a new design: focus starts in the name.
            // eslint-disable-next-line jsx-a11y/no-autofocus
            autoFocus
            value={name}
            isInvalid={!nameValid}
            isDisabled={pending}
            onChange={setName}
            onFocus={(event) => {
              event.target.select();
            }}
          />
          {!nameValid && (
            <p className={styles.fieldError}>
              {errorMessage({ code: "document.invalid_name", severity: "error" })}
            </p>
          )}
          <ListBox
            aria-label={t("newDesign.presets")}
            selectedKey={selected}
            onSelectionChange={choose}
            {...(pending && { disabledKeys: "all" as const })}
          >
            {presets.categories.map((category) => (
              <ListBoxSection
                key={category}
                title={messageOr(`preset.category.${category}`, category)}
              >
                {presets.presets
                  .filter((preset) => preset.category === category)
                  .map((preset) => (
                    <ListBoxItem
                      key={preset.id}
                      id={preset.id}
                      detail={sizeText(preset.width, preset.height)}
                    >
                      {messageOr(`preset.${preset.id}`, preset.id)}
                    </ListBoxItem>
                  ))}
              </ListBoxSection>
            ))}
            <ListBoxItem
              id={CUSTOM}
              {...(validSide(width) && validSide(height) && { detail: sizeText(width, height) })}
            >
              {t("newDesign.custom")}
            </ListBoxItem>
          </ListBox>
          <div className={styles.sizeFields}>
            {sideField(t("newDesign.width"), width, setWidth)}
            {sideField(t("newDesign.height"), height, setHeight)}
          </div>
          <p role="alert" className={styles.fieldError}>
            {error}
          </p>
          <DialogActions>
            <Button onPress={fromImage} isDisabled={pending}>
              {t("newDesign.fromImage")}
            </Button>
            <Button onPress={close} isDisabled={pending}>
              {t("home.cancel")}
            </Button>
            <Button
              variant="primary"
              type="submit"
              isDisabled={pending || !nameValid || !sizeValid}
            >
              {t("newDesign.create")}
            </Button>
          </DialogActions>
        </form>
      </Dialog>
    </Modal>
  );
}

/** The dialog while `file.newDesign` has it open, over any screen (FR-63, FR-68); the editor
 * is left only once the new project is stored. */
export function NewDesignRoot() {
  const { ui, engine, projects, jobs } = useServices();
  const navigate = useNavigate();
  // The recovery dialog replaces any other dialog (SPEC-EDT-010 FR-29).
  const failed = useStore(engine, (state) => state.status === "failed");
  const open = useStore(ui, (state) => state.newDesignOpen) && !failed;
  if (!open) return null;
  const close = () => {
    ui.getState().setNewDesignOpen(false);
  };
  return (
    <NewDesignDialog
      projects={projects}
      run={jobs?.run ?? null}
      close={close}
      onCreated={(projectId) => {
        // Closed before the editor mounts, so that its focus scope does not hold focus.
        void leaveCurrentSession()
          .finally(close)
          .then(() => navigate({ to: "/edit/$projectId", params: { projectId } }));
      }}
    />
  );
}
