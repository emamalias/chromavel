// The home screen's designs (SPEC-EDT-009 FR-41, FR-55 – FR-61, section 8): a list of cards,
// each a link to the editor with its thumbnail, name and time, and a menu button with Open,
// Rename, Duplicate, Download and Delete; the card's menu also opens with the context-menu
// key and Shift+F10. Rename asks in a dialog, Delete in an alert dialog; while an action
// runs the card is busy and its menu disabled. Changes to a design another tab has open
// are refused (FR-41).

import type { ProjectRecord, ProjectsClient } from "@chromavel/engine-client";
import {
  AlertDialog,
  Button,
  ContextMenu,
  Dialog,
  DialogActions,
  Ellipsis,
  IconButton,
  Menu,
  MenuItem,
  MenuSeparator,
  MenuTrigger,
  Modal,
  TextField,
  TOAST_TIMEOUT_MS,
  toastQueue,
} from "@chromavel/ui";
import {
  type KeyboardEvent,
  type MouseEvent,
  type SyntheticEvent,
  useId,
  useRef,
  useState,
} from "react";

import { fromKeyboard, isMenuKey, KEY_ECHO_MS } from "../../commands/shortcuts";
import { projectFileName } from "../../editor/file-name";
import type { LockManagerLike } from "../../editor/project-lock";
import { downloadBytes } from "../../editor/ProjectScreens";
import { errorMessage, projectErrorMessage, t } from "../../i18n/messages";
import styles from "./Home.module.css";
import { copyName, exactTime, relativeTime, validName, whileUnlocked } from "./home-actions";

export type GridProjects = Pick<
  ProjectsClient,
  "rename" | "duplicate" | "delete" | "pack" | "collect"
>;

export interface ProjectGridProps {
  records: readonly ProjectRecord[];
  /** Thumbnail URLs by project ID. */
  thumbnails: ReadonlyMap<string, string>;
  projects: GridProjects;
  locks: LockManagerLike | null;
  /** Opens the editor on project `id` (FR-56). */
  open: (id: string) => void;
  /** Announces a result politely (section 8). */
  announce: (message: string) => void;
  /** The present, for relative times. */
  now: Date;
}

type Action = "open" | "rename" | "duplicate" | "download" | "delete";

function codeOf(error: unknown): string {
  return typeof error === "object" &&
    error !== null &&
    "code" in error &&
    typeof error.code === "string"
    ? error.code
    : "project.storage_failed";
}

function failed(error: unknown): void {
  toastQueue.add({ title: projectErrorMessage(codeOf(error)) }, { timeout: TOAST_TIMEOUT_MS });
}

export function ProjectGrid({
  records,
  thumbnails,
  projects,
  locks,
  open,
  announce,
  now,
}: ProjectGridProps) {
  const [busy, setBusy] = useState<ReadonlySet<string>>(() => new Set());
  const [renaming, setRenaming] = useState<ProjectRecord | null>(null);
  const [deleting, setDeleting] = useState<ProjectRecord | null>(null);
  const [menu, setMenu] = useState<{ record: ProjectRecord; anchor: HTMLElement } | null>(null);
  const keyedAt = useRef(-Infinity);

  /** Runs `work` with the card busy; a failure is shown with its message. */
  const run = async (id: string, work: () => Promise<void>) => {
    setBusy((current) => new Set(current).add(id));
    try {
      await work();
    } catch (error) {
      failed(error);
    } finally {
      setBusy((current) => {
        const next = new Set(current);
        next.delete(id);
        return next;
      });
    }
  };

  const act = (record: ProjectRecord, action: Action) => {
    switch (action) {
      case "open":
        open(record.id);
        return;
      case "rename":
        setRenaming(record);
        return;
      case "delete":
        setDeleting(record);
        return;
      case "duplicate":
        void run(record.id, async () => {
          const name = copyName(record.name);
          // The source is claimed as by a rename (FR-8), so its lock is respected.
          await whileUnlocked(locks, record.id, () => projects.duplicate(record.id, name));
          announce(t("home.duplicated", { name }));
        });
        return;
      case "download":
        // The stored version, also while another tab has the design open (FR-41, FR-50).
        void run(record.id, async () => {
          const { file, missing } = await projects.pack(record.id);
          const fileName = projectFileName(record.name, t("editor.untitled"));
          downloadBytes(file, fileName, "application/octet-stream");
          toastQueue.add(
            {
              title: t("project.copy.done", { file: fileName }),
              ...(missing > 0 && { description: t("project.copy.missing", { count: missing }) }),
            },
            { timeout: TOAST_TIMEOUT_MS },
          );
        });
        return;
    }
  };

  const remove = (record: ProjectRecord) => {
    setDeleting(null);
    void run(record.id, async () => {
      await whileUnlocked(locks, record.id, () => projects.delete(record.id));
      announce(t("home.deleted", { name: record.name }));
      // FR-61: after a deletion, the assets no project uses any more.
      void projects.collect().catch(() => undefined);
    });
  };

  return (
    <>
      <ul className={styles.grid} aria-label={t("home.list")}>
        {records.map((record) => (
          <Card
            key={record.id}
            record={record}
            thumbnail={thumbnails.get(record.id) ?? null}
            busy={busy.has(record.id)}
            now={now}
            open={open}
            act={(action) => {
              act(record, action);
            }}
            openMenu={(anchor, timeStamp) => {
              keyedAt.current = timeStamp;
              setMenu({ record, anchor });
            }}
            keyedAt={keyedAt}
          />
        ))}
      </ul>
      {menu !== null && (
        <ContextMenu
          anchor={menu.anchor}
          aria-label={t("home.actions", { name: menu.record.name })}
          onClose={() => {
            const link = menu.anchor.querySelector("a");
            setMenu(null);
            link?.focus();
          }}
          onAction={(key) => {
            act(menu.record, key as Action);
          }}
        >
          <CardMenuItems />
        </ContextMenu>
      )}
      {renaming !== null && (
        <RenameDialog
          record={renaming}
          close={() => {
            setRenaming(null);
          }}
          rename={async (name) => {
            await whileUnlocked(locks, renaming.id, () => projects.rename(renaming.id, name));
            announce(t("home.renamed", { name }));
          }}
        />
      )}
      <AlertDialog
        isOpen={deleting !== null}
        title={t("home.delete.title", { name: deleting?.name ?? "" })}
        action={{
          label: t("home.cancel"),
          onPress: () => {
            setDeleting(null);
          },
        }}
        secondaryActions={
          <Button
            variant="danger"
            onPress={() => {
              if (deleting !== null) remove(deleting);
            }}
          >
            {t("home.delete")}
          </Button>
        }
      >
        <p>{t("home.delete.body")}</p>
        {deleting !== null && !deleting.exported && <p>{t("home.delete.hint")}</p>}
      </AlertDialog>
    </>
  );
}

function CardMenuItems() {
  return (
    <>
      <MenuItem id="open">{t("home.open")}</MenuItem>
      <MenuItem id="rename">{t("home.rename")}</MenuItem>
      <MenuItem id="duplicate">{t("home.duplicate")}</MenuItem>
      <MenuItem id="download">{t("home.download")}</MenuItem>
      <MenuSeparator />
      <MenuItem id="delete">{t("home.delete")}</MenuItem>
    </>
  );
}

interface CardProps {
  record: ProjectRecord;
  thumbnail: string | null;
  busy: boolean;
  now: Date;
  open: (id: string) => void;
  act: (action: Action) => void;
  openMenu: (anchor: HTMLElement, timeStamp: number) => void;
  keyedAt: { current: number };
}

function Card({ record, thumbnail, busy, now, open, act, openMenu, keyedAt }: CardProps) {
  const item = useRef<HTMLLIElement>(null);
  const [width, height] = record.artboard ?? [4, 3];
  const onClick = (event: MouseEvent<HTMLAnchorElement>) => {
    // The browser's own "open in a new tab" and its modifiers keep working (FR-56).
    if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) {
      return;
    }
    event.preventDefault();
    open(record.id);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLAnchorElement>) => {
    if (!isMenuKey(event.nativeEvent) || busy || item.current === null) return;
    event.preventDefault();
    openMenu(item.current, event.timeStamp);
  };
  const onContextMenu = (event: MouseEvent<HTMLAnchorElement>) => {
    // The event Chromium sends for the key that has just opened the menu; a pointer's
    // secondary click keeps the browser's menu for links.
    if (fromKeyboard(event.nativeEvent) && event.timeStamp - keyedAt.current < KEY_ECHO_MS) {
      event.preventDefault();
    }
  };
  return (
    <li ref={item} className={styles.card} aria-busy={busy || undefined}>
      <a
        className={styles.link}
        href={`/edit/${record.id}`}
        onClick={onClick}
        onKeyDown={onKeyDown}
        onContextMenu={onContextMenu}
      >
        <span
          className={styles.thumbnail}
          style={{ aspectRatio: `${String(width)} / ${String(height)}` }}
        >
          {thumbnail !== null && <img src={thumbnail} alt={""} loading="lazy" decoding="async" />}
        </span>
        <span className={styles.name}>{record.name}</span>
        <time className={styles.time} dateTime={record.modified} title={exactTime(record.modified)}>
          {t("home.edited", { time: relativeTime(record.modified, now) })}
        </time>
      </a>
      <div className={styles.cardEnd}>
        {busy && (
          <span
            className={styles.busy}
            role="status"
            aria-label={t("home.busy", { name: record.name })}
          />
        )}
        <MenuTrigger>
          <IconButton
            label={t("home.actions", { name: record.name })}
            icon={Ellipsis}
            isDisabled={busy}
          />
          <Menu
            onAction={(key) => {
              act(key as Action);
            }}
          >
            <CardMenuItems />
          </Menu>
        </MenuTrigger>
      </div>
    </li>
  );
}

interface RenameDialogProps {
  record: ProjectRecord;
  close: () => void;
  /** Renames the stored design; rejects with the request's error. */
  rename: (name: string) => Promise<void>;
}

/** The home screen's rename dialog (FR-58, section 8). */
function RenameDialog({ record, close, rename }: RenameDialogProps) {
  const [draft, setDraft] = useState(record.name);
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const message = useId();
  const submit = (event?: SyntheticEvent) => {
    event?.preventDefault();
    const name = validName(draft);
    if (name === null) {
      setError(errorMessage({ code: "document.invalid_name", severity: "error" }));
      return;
    }
    if (name === record.name) {
      close();
      return;
    }
    setPending(true);
    rename(name).then(close, (reason: unknown) => {
      setPending(false);
      setError(projectErrorMessage(codeOf(reason)));
    });
  };
  return (
    <Modal
      isOpen
      onOpenChange={(isOpen) => {
        if (!isOpen) close();
      }}
    >
      <Dialog title={t("home.rename.title")}>
        <form onSubmit={submit} className={styles.form}>
          <TextField
            label={t("home.rename.field")}
            // The user asked to rename: focus starts in the field.
            // eslint-disable-next-line jsx-a11y/no-autofocus
            autoFocus
            value={draft}
            isInvalid={error !== null}
            isDisabled={pending}
            {...(error !== null && { "aria-describedby": message })}
            onChange={(value) => {
              setDraft(value);
              setError(null);
            }}
            onFocus={(event) => {
              event.target.select();
            }}
          />
          <p id={message} role="alert" className={styles.fieldError}>
            {error}
          </p>
          <DialogActions>
            <Button onPress={close} isDisabled={pending}>
              {t("home.cancel")}
            </Button>
            <Button variant="primary" type="submit" isDisabled={pending}>
              {t("home.rename.confirm")}
            </Button>
          </DialogActions>
        </form>
      </Dialog>
    </Modal>
  );
}
