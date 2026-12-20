# SPEC-EDT-009 — Project Lifecycle and Local Storage

| | |
| --- | --- |
| **Status** | Implemented |
| **Milestone** | [M3.11](../../roadmap/phase-03-editor.md#m311--project-lifecycle-and-local-storage) |
| **Features** | PL-03, PL-12, TP-08, IO-13 |
| **Priority** | P0 |
| **Owner crates and packages** | `chromavel-engine` (`DocumentDirty`, `SetDocumentName`, the thumbnail picture, the project jobs in `jobs`), `chromavel-io` (`ProjectWriter`), `chromavel-render` (the missing-image icon), `chromavel-wasm` (the job worker's project functions, the thumbnail's worker message), `packages/engine-client` (generated types, `renderThumbnail`, `src/projects`: the project store in the job worker, the index, `ProjectsClient`), `apps/web/src/features/projects` (home screen, new-design dialog, size presets, autosave, the project lock, files, storage messages), `apps/web/src/features/notices` (engine notices), `apps/web/src/editor` (opening by route, the title, the banner), `apps/web/src/commands` (the File menu's commands), `apps/web/src/app` (routes, screens, the failure dialog) |
| **Last updated** | 2026-12-21 |

## 1. Feature overview

Everything between "New design" and a file on the user's disk, without a server: a home screen that lists the projects stored in this browser with their thumbnails, a dialog that creates a design from a size preset, custom dimensions or an image, an editor that opens a stored project by its address and saves every change by itself within five seconds, and commands that write a project to a `.chromavel` file and open one. The specification also says what happens when storage fails, when the same project is opened in two tabs, and after the engine stops.

Projects are stored in the browser's Origin Private File System, one `document.json` per project next to the asset store that all projects share ([SPEC-AST-001](../assets/local-asset-store.md)), with an index in IndexedDB. The engine produces and consumes the document's bytes ([SPEC-ENG-004](../engine/project-file-format.md)); the job worker writes and reads them and builds and reads project files with the engine's own code; the page decides when. In the interface a project is called a **design**; in this specification and in code it is a project ([glossary](../../glossary.md)).

Two small tasks of the milestone are specified here because reopened projects are where they are first needed: engine notices shown to the user ([T-0176](../../tasks/backlog.md)) and an icon on the placeholder of a missing image ([T-0206](../../tasks/backlog.md)).

Already specified and only used here: the container and the `document.json` encoding, `LoadDocument` and `SerializeDocument` (SPEC-ENG-004); the asset store, the job worker and `ImportImage` (SPEC-AST-001); the shell, its routes, the command registry and the failure dialog ([SPEC-EDT-010](application-shell.md)); the shortcut map ([SPEC-EDT-008](clipboard-shortcuts-and-context-menus.md)).

Out of scope: accounts, cloud projects and sync (M6.3); version history (M9.4) and restoring the undo history of an earlier session ([KL-14](../../tasks/known-limitations.md#kl-14--undo-history-is-per-session)); editing one project in two tabs at once (M9.5); templates (Phase 6); export to PNG and JPEG (M3.12); several artboards and pages in the new-design dialog (not offered: [SPEC-EDT-012](artboards-and-pages.md), M3.14, adds artboards and pages in the editor, and its "Add artboard…" dialog shares this dialog's size chooser); folders, search, sorting choices and a trash on the home screen; per-project interface state such as expanded layers or last-used styles (open question 14); persisted working copies of oversized images (open question 15); installing the application or working offline through a service worker.

## 2. User stories

- **US-1:** As a user, I open Chromavel and see my designs with a picture of each and when I last worked on it.
- **US-2:** As a user, I start a design at a common size, at a size I type, or at the size of a photo I choose.
- **US-3:** As a user, I never press "save": I close the tab, come back the next day, and the design is as I left it ([J3](../../product/user-journeys.md)).
- **US-4:** As a user, I rename, duplicate and delete designs.
- **US-5:** As a user, I save a design to a file on my disk as a backup, and open that file in another browser or on another machine.
- **US-6:** As a user, when the browser cannot store my work I am told at once, and I can still download it.
- **US-7:** As a user, opening the same design in a second tab cannot destroy what I did in the first.
- **US-8:** As a user, after the editor stops with an error I get my design back as it was last saved.
- **US-9:** As a user, I am told when the canvas cannot draw, when a font or an image is missing, and I can tell a missing image from one still loading.
- **US-10:** As a keyboard-only or screen-reader user, I do all of this without a pointer and hear what happened.
- **US-11:** As a developer, I read a file saved by the browser with the command-line tool, and open a file the tool wrote in the browser.

## 3. Functional requirements

Commands, queries and events in `code font` are those of [SPEC-ENG-003](../engine/engine-bridge.md) section 7 or of section 7 below. `Mod` is Cmd on Apple platforms and Ctrl elsewhere. Terms used throughout:

- A **project** is a document with its assets and metadata; its **project ID** names it in this browser (FR-2).
- The **stored document** of a project is its `document.json` in the Origin Private File System (OPFS).
- The **index** is the IndexedDB object store with one **record** per project (FR-3, section 6).
- The **asset store** is the shared `assets/` directory of SPEC-AST-001.
- The **job worker** is the worker of SPEC-AST-001 section 5; here it also owns project storage.
- The **home screen** is the start screen of SPEC-EDT-010 at `/`; the **editor** is `/edit/:projectId`.
- A change is **unsaved** from its `DocumentDirty` event until a save that serialized it has completed (FR-29).

### Storage

| ID | Requirement |
| --- | --- |
| FR-1 | **Layout.** A project must be stored as `projects/<projectId>/document.json` in OPFS: the bytes `SerializeDocument` gave, unchanged. Its assets are in the shared asset store, `assets/<hash>`, and are never copied per project. Nothing else of a project is kept in OPFS. |
| FR-2 | **Project ID.** A project ID must be a version 4 UUID in lowercase from `crypto.randomUUID()`, chosen when the project is created or imported, independent of the document's `DocumentId`, and never changed or reused. It is the `projectId` of the editor's route. |
| FR-3 | **Index.** The IndexedDB database `chromavel` must hold the object store `projects`, keyed by project ID, with one record per project (section 6): name, creation and modification times, size, artboard size, format version, asset hashes, thumbnail, save sequence, and whether the project was ever saved to a file. |
| FR-4 | **One source of truth.** The document's `name` is the project's name. The record's name, artboard size, format version and asset hashes are a cache of the stored document, computed from its bytes by the engine's code in the job worker (`documentSummary`, FR-17) at every write. TypeScript must never parse `document.json` or a project file. |
| FR-5 | **Atomic write.** A stored document must be replaced by writing the new bytes to `document.json.partial` through a synchronous access handle, flushing and closing it, and moving it onto `document.json` (`FileSystemFileHandle.move`, which replaces the destination). A write that stops at any point before the move leaves the previous `document.json` complete ([NFR-61](../../product/non-functional-requirements.md#reliability-and-data-safety)). A leftover `.partial` file is never read as a document; the next write truncates it, and deleting the project removes it. |
| FR-6 | **Without `move`.** Where the browser has no `move`, the write must go through a complete second copy: write `document.next.json`, flush and close it; write `document.json` in place; remove `document.next.json`. On opening, a `document.next.json` that the engine reads completely (`documentSummary` succeeds) is the newer version: it is written over `document.json` and removed before the document is read; one that does not read is removed. In browsers with `move` this file is never written and, if found, is handled the same way. |
| FR-7 | **Order.** Creating a project must write its stored document first and its record second; deleting must remove the record first and the directory second. A record therefore always names a complete stored document, and a directory without a record is garbage (FR-61). |
| FR-8 | **Save sequence.** Every write of a stored document must first claim it in one index transaction: read the record, fail with `project.conflict` unless its `saveSeq` equals the value the writer last read or wrote, and store `saveSeq + 1`. Only then is the document written (FR-5), and the record's other fields are updated in a second transaction. A missing record fails with `project.storage_cleared`. Renaming and duplicating from the home screen claim the same way. |
| FR-9 | **In the job worker.** Every OPFS and index write, and every read of a stored document, must run in the job worker. Project storage requests are served before engine jobs that are queued, and after the one job step in progress. Building an archive adds one asset per step, so that a save never waits for a whole archive. |
| FR-10 | **Other tabs.** After a project is created, written, renamed or deleted, the job worker's client must post `{ type: "changed", id }` on the `BroadcastChannel` named `chromavel.projects`; a home screen in any tab reloads its list on that message. |
| FR-11 | **No storage.** When `navigator.storage.getDirectory()` or opening the index fails (private windows of some browsers, storage turned off), every storage request must fail with `project.storage_unavailable`: the home screen says that designs cannot be stored in this browser window, and creating and opening files are refused with that message ([KL-45](../../tasks/known-limitations.md#kl-45--no-designs-without-browser-storage)). |

### Engine

| ID | Requirement |
| --- | --- |
| FR-12 | **`DocumentDirty`.** The session must emit `DocumentDirty { revision }` whenever the content of the document changed while it handled a message: a committed transaction, `Undo`, `Redo`, an applied remote transaction, and a preview of an interaction that was applied, replaced or cancelled. At most one event is emitted per handled message, after its view-model patches. `NewDocument` and `LoadDocument` emit none; neither do selection, viewport and tool changes. `revision` is the document's revision as `DocumentInfo.revision` gives it. |
| FR-13 | **`SetDocumentName`.** The command `SetDocumentName { name }` must set the document's name with one `SetDocumentProps` op in one transaction: one history step labeled `command.set_document_name`, undoable. The name is trimmed of white space at both ends; an empty name, or one longer than 200 characters, fails with `document.invalid_name` and changes nothing; the name the document already has records nothing. It is refused in read-only sessions (`session.read_only`) and without a document (`session.no_document`). |
| FR-14 | **Thumbnail.** The engine must draw a picture of the first artboard of the first page, with its background, scaled so that neither side exceeds a given number of pixels, never enlarged, encoded as an 8-bit RGBA PNG. A document without an artboard, a session without a renderer, and an export the renderer refuses give no picture. |
| FR-15 | **New document bytes.** The job function `newDocument` must answer with the `document.json` bytes of the document `NewDocument` would create from the same parameters, by running that command in a session of its own. |
| FR-16 | **Rewrite.** The job function `rewriteDocument` must read `document.json` bytes of any supported format version (migrated, validated), optionally set the name and optionally give the document a new `DocumentId`, and answer with the bytes at the current format version. Everything else is written back as read, unknown data included (SPEC-ENG-004 FR-6). |
| FR-17 | **Summary.** The job function `documentSummary` must answer, for `document.json` bytes of any supported version: the document's ID and name, its format version, the size of the first artboard of the first page (absent without one), and the hash of every entry of the asset table. |
| FR-18 | **Packing.** The job worker must build a project file with `chromavel_io::ProjectWriter`: the manifest first, the document, the thumbnail when given, then the referenced assets in hash order, each added in its own step from the asset store. The bytes must equal those `chromavel_io::write_project` gives for the same inputs. A referenced asset the store does not hold is left out and counted (SPEC-ENG-004 section 9); an archive that would exceed 1 GiB fails with `project.too_large` ([KL-44](../../tasks/known-limitations.md#kl-44--large-project-files-in-the-browser)). |
| FR-19 | **Unpacking.** The job worker must read a project file with `chromavel_io::read_project` and its limits: the manifest, the migrated document at the current format version, the load report, the thumbnail, and each available asset on request. A file over 1 GiB is refused before reading (`project.too_large`); every other failure is one of the `format.*` codes of SPEC-ENG-004. |

### Opening a project in the editor

| ID | Requirement |
| --- | --- |
| FR-20 | **By route.** `/edit/:projectId` must open the stored project of that ID: read its record, take the project lock (FR-36), read the stored document, and dispatch `LoadDocument { bytes, formatVersion }` with the record's format version. The header's title and the document title then show `DocumentInfo.name`. This replaces SPEC-EDT-010 FR-2 and FR-3: the editor no longer creates a design for an unknown ID. |
| FR-21 | **Loading.** Until the document is loaded, the editor must show its shell with the canvas host's loading state ("Opening the design…"); the editing commands are disabled, as without a document. |
| FR-22 | **Not found.** A `projectId` that is not a UUID, or that has no record, must show the screen "Design not found" with a link "Back to your designs". Nothing is created. |
| FR-23 | **Cannot be opened.** When the stored document is missing or `LoadDocument` fails, the editor must show the screen "This design can't be opened" with the reason: for `format.too_new`, that the design was saved by a newer version of Chromavel, with both versions ([NFR-63](../../product/non-functional-requirements.md#reliability-and-data-safety)); otherwise that its data is damaged. The screen offers "Download the stored data", which downloads the stored `document.json` as it is when there is one, and "Back to your designs". The stored document is not changed and nothing is saved from this screen. |
| FR-24 | **Load report.** When `LoadDocument`'s report is not clean, the editor must show one notice after opening that says what was noticed (FR-77): migrated from an older version, images or fonts missing, values corrected, unknown content kept. |
| FR-25 | **Title.** The header's title must be a button named "Rename design" that shows the document's name; activating it, or the command `file.rename`, turns it into a text field holding the name, selected. `Enter` or leaving the field sends `SetDocumentName`; `Escape` leaves the name as it was. A rejected name shows its `error.<code>` message and keeps the field open. The title remains the page's level-1 heading. |
| FR-26 | **Leaving.** Leaving the editor for another screen must first run a save if a change is unsaved, then refresh the thumbnail (FR-34), then release the project lock. The navigation does not wait longer than 2 s for these. |
| FR-27 | **History.** The undo history of an earlier session is not restored: a project opens with an empty history (KL-14). |

### Autosave

| ID | Requirement |
| --- | --- |
| FR-28 | **When.** While a project is open and the editor may write it (FR-36 – FR-40), a save must start 1 s after the last `DocumentDirty`, and at the latest 5 s after the first change that is unsaved ([NFR-60](../../product/non-functional-requirements.md#reliability-and-data-safety)). There is no "Save" command for the browser's copy. |
| FR-29 | **What.** A save must: query `SerializeDocument`; hand the bytes to the job worker without copying or parsing them on the page; there, claim the record (FR-8), write the stored document (FR-5), compute its summary (FR-17), and update the record's name, modification time, size, artboard size, format version and asset hashes. The save has completed when the record is updated. A save that falls into an interaction stores the document with the interaction's preview, as `SerializeDocument` gives it; the commit or the cancellation is a later change (FR-12) and is saved in turn. |
| FR-30 | **One at a time.** At most one save may run per editor. Changes during a save make the next one start when it ends, at once if the 5 s of FR-28 have passed and after the 1 s pause otherwise. |
| FR-31 | **At once.** A save must start immediately, without the pause, when the page becomes hidden (`visibilitychange`), on `pagehide`, when the editor is left (FR-26), and before the lock is handed to another tab (FR-38), if a change is unsaved. |
| FR-32 | **Closing the tab.** While a change is unsaved, or a save is running or has failed, a `beforeunload` handler must ask the browser to confirm leaving. At every other time the page closes without a question. |
| FR-33 | **State.** The status bar must show the state of the browser's copy as text: "Saving…" while a change is unsaved or a save runs, "All changes saved" otherwise, and "Changes not saved" while a save has failed (FR-42). The text is not a live region; only the failure is announced (FR-42). |
| FR-34 | **Thumbnail.** After the first completed save of an editing session, after a completed save when the stored thumbnail is older than 30 s, and when the editor is left, the editor must ask the engine for the thumbnail at 512 px (FR-14) and store it in the record. Without a picture the record keeps the thumbnail it has. Storing a thumbnail does not change `saveSeq` or the modification time. |
| FR-35 | **Assets.** Autosave writes no asset: images are stored when they are imported (SPEC-AST-001). A save only records which hashes the document's asset table names. |

### One project, several tabs

| ID | Requirement |
| --- | --- |
| FR-36 | **Lock.** An editor must hold the Web Lock `chromavel.project.<projectId>`, exclusive, from before it reads the stored document until it leaves the project. It asks with `ifAvailable`. |
| FR-37 | **Already open.** When the lock is held elsewhere, the editor must not load the project and must show the screen "This design is open in another tab" with "Open here" and "Back to your designs". |
| FR-38 | **Open here.** "Open here" must post `{ type: "release", id }` on `chromavel.projects` and ask for the lock again, waiting up to 2 s; if it is still held, it takes it with `steal`. An editor that receives `release` for its project saves at once if a change is unsaved, releases the lock when that save has ended, and shows the dialog of FR-39. The tab that asked then opens the project as FR-20. |
| FR-39 | **Lock lost.** An editor whose lock was released on request or stolen (its lock request rejects with `AbortError`) must stop saving at once and for good, and show a dialog that cannot be dismissed: "This design was opened in another tab. Changes made here are no longer saved." with "Download a copy" (FR-42) and "Back to your designs". |
| FR-40 | **Second line.** A save that fails with `project.conflict` (FR-8) must be treated as a lost lock (FR-39). Where the browser has no Web Locks, FR-36 – FR-38 do not apply and this rule alone prevents one tab from overwriting another's work. |
| FR-41 | **From the home screen.** Renaming, duplicating and deleting a project must be refused, with the message "This design is open in another tab", while its lock is held. Downloading is allowed and gives the stored version. |

### Storage failures and warnings

| ID | Requirement |
| --- | --- |
| FR-42 | **Failure.** When a save fails for another reason than a conflict (quota exceeded, an OPFS or index error, the record gone, the job worker failed), the editor must show a banner above the canvas that stays until a save completes: "Your changes can't be saved in this browser." with the reason's message, "Download a copy" and "Try again". It is an alert for assistive technology when it appears. The editor keeps working; the next change, and "Try again", start a save again. |
| FR-43 | **Download a copy.** "Download a copy" must build a project file from the document as the editor holds it (`SerializeDocument`), with the assets the store has and the record's thumbnail, and hand it to the browser as a download named after the design (FR-49). Assets the store no longer has are reported: "{count} images could not be included". It must work when the project cannot be written, and after the lock was lost. |
| FR-44 | **Nearly full.** When `navigator.storage.estimate()` reports usage of 90% of the quota or more, the home screen and the editor must show a warning: "Browser storage is almost full. Download copies of your designs and delete what you no longer need." The estimate is read when the home screen opens, when a project opens and after each failed save. |
| FR-45 | **Persistence.** When the user creates or imports a project and `navigator.storage.persisted()` is false, the application must call `navigator.storage.persist()` once in that action, without waiting for its answer. It is never called when the application loads. |
| FR-46 | **Not a backup.** While storage is not persistent and at least one project was never saved to a file, the home screen must show a note: "{count} designs are stored only in this browser, which may clear them. Download a copy of what you want to keep." ([KL-03](../../tasks/known-limitations.md#kl-03--browser-storage-is-not-a-backup)). The home screen also shows the storage in use and the quota, as the browser estimates them. |

### Files

| ID | Requirement |
| --- | --- |
| FR-47 | **Save to file.** The editor command `file.saveToFile` must write the open project to a `.chromavel` file: the document as the editor holds it, its referenced assets, the record's thumbnail, and a manifest whose creation time is the record's and whose modification time is the present. Where the browser has `showSaveFilePicker`, the picker opens first, within the user's action, and the file is then written through the chosen handle; elsewhere the file is downloaded. Success is a toast "Saved to {file}" and sets the record's `exported`. |
| FR-48 | **Again.** Where a file handle was chosen, later runs of `file.saveToFile` for the same project in the same editor session must write that file again without a picker. The handle is not kept beyond the session. |
| FR-49 | **File name.** The suggested name must be the design's name with characters that file systems refuse (`/ \ : * ? " < > |` and control characters) replaced by `-`, at most 100 characters, "Untitled design" when nothing is left, with the extension `.chromavel`. |
| FR-50 | **Download from the home screen.** A card's "Download" must build the file from the stored document, in the job worker, and download it; it sets `exported`. |
| FR-51 | **Open file.** The command `file.openFile`, on the home screen and in the editor, must let the user choose `.chromavel` files (`showOpenFilePicker` where it exists, otherwise a file input), and the home screen must accept such files dropped on it. Each file is imported (FR-52); when exactly one was imported, it is opened in the editor. |
| FR-52 | **Import.** Importing a file must, in the job worker: read it (FR-19); put every available asset into the asset store; give the document a new `DocumentId` when a project of this browser already has the file's (FR-16); write the document at the current format version as a new project with a new project ID; and store a record with the document's name, the manifest's creation time when it is a valid time (otherwise the present), the present as modification time, the file's thumbnail when it has one, and `exported: true`. The file itself is not kept. |
| FR-53 | **Import messages.** A file that cannot be read must produce a message naming the file and the reason from its `format.*` code, and store no project. A load report that is not clean produces the notice of FR-24 when the project is opened; missing or damaged assets in the file are named in a toast at import. |
| FR-54 | **Round trip.** A file written by FR-47 or FR-50 must be a valid project file of SPEC-ENG-004: `chromavel validate` accepts it and `chromavel render` draws it. A file written by the command-line tool must import by FR-52. |

### Home screen

| ID | Requirement |
| --- | --- |
| FR-55 | **List.** `/` must list every project of the index, most recently modified first, as cards in a grid: the thumbnail, or a neutral placeholder with the artboard's proportions when there is none; the name; and "Edited {relative time}" (`Intl.RelativeTimeFormat` in the negotiated locale, with the exact date and time as the element's `title` and `datetime`). While the index is read the screen shows a loading state; with no project, the empty state of SPEC-EDT-010 FR-1. |
| FR-56 | **Open.** Activating a card must open `/edit/<projectId>`. A card is a link, so the browser's own "open in new tab" works. |
| FR-57 | **Actions.** The home screen must offer "New design" (`file.newDesign`, FR-63) and "Open file…" (`file.openFile`), and each card a menu button named "Actions for {name}" with: Open, Rename, Duplicate, Download, Delete. |
| FR-58 | **Rename.** "Rename" must open a dialog with a text field holding the name; confirming rewrites the stored document with the new name (FR-16, FR-8, FR-5) and updates the record. The rules for names are those of FR-13. |
| FR-59 | **Duplicate.** "Duplicate" must create a new project from the stored document with a new project ID, a new `DocumentId` and the name "{name} copy", the same thumbnail, the present as both times and `exported: false`. Assets are shared through the store. The copy appears first in the list and is not opened. |
| FR-60 | **Delete.** "Delete" must ask for confirmation in an alert dialog that names the design and says that this cannot be undone, with a hint to download it first when it was never saved to a file. Confirming removes the record and the project's directory. Assets are removed only by FR-61. |
| FR-61 | **Unused assets.** When the home screen has been shown and the page is idle, and after a deletion, the job worker must delete from the asset store every file that no record's asset hashes name and whose last modification is more than 24 h ago, every `.partial` file there of that age, and every directory under `projects/` without a record whose content is that old. If any record's asset hashes are unknown (its stored document could not be summarized), nothing is deleted from the asset store. |
| FR-62 | **Refresh.** The list must update without a reload when a project changes in this or another tab (FR-10). |

### New design

| ID | Requirement |
| --- | --- |
| FR-63 | **Dialog.** `file.newDesign` must open the dialog "New design" with: a name field, prefilled "Untitled design"; the size presets grouped by category, one of which is selected (initially "Presentation", 1,920 × 1,080); the custom width and height; "From image…"; and the buttons "Create" and "Cancel". |
| FR-64 | **Presets.** The presets must come from one data file (section 6): an ID, a category, and a width and height in pixels each. Names and category titles are catalog messages keyed by the IDs; none is a brand name. A preset shows its name and its size ("1,080 × 1,080 px"). Adding a preset is a change to the data file and the catalog only. |
| FR-65 | **Custom size.** Width and height must be number fields in pixels that accept whole numbers from 1 to 16,384 ([NFR-34](../../product/non-functional-requirements.md#memory-and-limits)); choosing a preset fills them, and editing them selects "Custom". A value outside the range is marked invalid with the message "Enter a whole number from 1 to 16,384", and "Create" is disabled while a field is invalid or the name breaks FR-13. |
| FR-66 | **Create.** "Create" must build the document (`newDocument` with the name, the localized page and artboard names, the size and a white background), store it as a new project, request persistence (FR-45) and open `/edit/<projectId>`. While it runs the buttons are disabled; a failure is shown in the dialog with its message, and the dialog stays open. |
| FR-67 | **From image.** "From image…" must let the user choose one image file of the types SPEC-AST-001 supports, import it into the asset store through the job worker, and create the project with an artboard of the image's oriented pixel size; when a side exceeds 16,384 px, both are scaled by the same factor so that the longer side is 16,384, rounded to whole pixels. The name field's value is used unless it is still the default, in which case the file's name without its extension is. After the editor has loaded the project, it submits `ImportImage` with the file's bytes and no target: the image is placed centered on the artboard at its pixel size, scaled down to fit when larger (SPEC-AST-001 FR-9), so it covers the artboard, and it is selected. A file that cannot be imported shows the message of SPEC-EDT-004 FR-24 in the dialog and creates nothing. |
| FR-68 | **In the editor.** In the editor, `file.newDesign` and `file.openFile` open the dialog or the picker over the editor; the editor is left (FR-26) only when the new project has been stored. "Back to your designs" (`file.home`) navigates to `/`. |

### Recovery

| ID | Requirement |
| --- | --- |
| FR-69 | **After the engine stopped.** When the engine fails while a project is open ([NFR-64](../../product/non-functional-requirements.md#reliability-and-data-safety)), the failure dialog of SPEC-EDT-010 FR-29 must also say when the design was last saved ("Your design was last saved at {time}. Reloading opens that version."), or that it was never saved. "Reload" reloads the page, which opens the project from its stored document by FR-20. No save is attempted after the failure. |
| FR-70 | **Partial files.** Opening never reads `document.json.partial`, whatever the state of `document.json` (FR-5); a `document.next.json` is used only by FR-6. |

### Engine notices and the missing-image icon

| ID | Requirement |
| --- | --- |
| FR-71 | **Notices.** Every `Notice` event the editor receives must be shown to the user as a toast with the localized message of its code and parameters, in the toast region of SPEC-EDT-010: warnings and errors stay until closed, information closes by itself. The same code with the same parameters is shown once per 10 s. Notices a feature already shows itself (the import messages of SPEC-EDT-004 FR-24, the paste messages of SPEC-EDT-008) are not shown twice. |
| FR-72 | **The canvas cannot draw.** While the engine has no renderer (`gpu.unavailable`), or after `gpu.error` or `gpu.device_lost` that was not recovered, the canvas host must show a message over the canvas instead of an empty pasteboard: what happened and that a current browser with hardware acceleration is needed, with "Reload". Editing commands keep working. |
| FR-73 | **Missing images and fonts.** When `DocumentInfo.missingAssets` or `missingFonts` becomes non-empty, or gains entries, the editor must show one notice with the counts: "{count} images are missing from this browser" and "{count} fonts are not available; another font is shown". |
| FR-74 | **Icon.** The renderer must draw the placeholder of an image whose asset is missing (`asset.missing`) with an icon at its center, a picture frame with a diagonal stroke, on the placeholder's fill; the placeholder of an image that is still loading stays plain. The icon is at most 48 px on screen and never larger than half the node's shorter side; it is drawn in export as well. |

The commands this specification registers or changes:

| Command ID | Title | Screens | What it does | Shortcut |
| --- | --- | --- | --- | --- |
| `file.newDesign` | New design… | All | FR-63 (changed: it opened an editor at once) | — ([KL-08](../../tasks/known-limitations.md#kl-08--shortcuts-reserved-by-the-browser)) |
| `file.openFile` | Open file… | All | FR-51 | `Mod`+`O` |
| `file.saveToFile` | Save to file… | Editor | FR-47 | `Mod`+`S` |
| `file.rename` | Rename design | Editor | FR-25 | — |
| `file.home` | Back to your designs | Editor | FR-68 | — |

The File menu holds, in this order: New design…, Open file…; a separator; Save to file…, Rename design; a separator; Place image… (existing); a separator; Back to your designs. On the home screen it holds New design… and Open file…. The two shortcuts join the map of SPEC-EDT-008 FR-36, matched by `key`.

## 4. Technical requirements

| ID | Requirement |
| --- | --- |
| TR-1 | **Autosave interval** (NFR-60). A save starts at most 5 s after the first unsaved change, measured on the page's clock from the `DocumentDirty` event to the `SerializeDocument` query. The save itself is not bounded by this number; a storage request waits at most for the one job step in progress (FR-9). |
| TR-2 | **No dropped frame.** Autosave does no work on the page beyond passing one buffer: with a document of 500 nodes in Chromium on a developer machine, no main-thread task attributable to a save exceeds 50 ms ([NFR-06](../../product/non-functional-requirements.md#interaction)) and no animation frame of the page is missed during saves (T-30). In the engine's worker, `SerializeDocument` of that document takes at most 5 ms on average in a native release build, and input-to-frame latency during a drag that spans a save stays within [NFR-02](../../product/non-functional-requirements.md#interaction). On CI the browser times are reported, and recorded as debt if they cannot be held there. |
| TR-3 | **Atomic** (NFR-61). At no moment during a save is `document.json` incomplete in browsers with `move`; without it, a complete copy exists in `document.json` or `document.next.json` at every moment (FR-6). Verified by stopping a write between its steps (T-6, T-23). |
| TR-4 | **Opening** ([NFR-14](../../product/non-functional-requirements.md#loading-and-size)). From navigation to `/edit/<id>` with the application loaded to the first complete frame takes at most 2 s for the reference document. The reference document waits for T-0091; until then the time is measured on a 500-node document built by the test and on the version 1 format fixture, and recorded (T-30). |
| TR-5 | **Home screen.** With 200 projects, the list is shown within 500 ms of the navigation at the median in Chromium on a developer machine, reported on CI. Thumbnails are decoded lazily by the browser (`loading="lazy"`); object URLs are revoked when cards are removed. |
| TR-6 | **Untrusted input** ([NFR-65](../../product/non-functional-requirements.md#reliability-and-data-safety), [security.md](../../architecture/security.md#untrusted-content)). Project files, stored documents (which the user or another build may have damaged) and image files are untrusted: no input makes the engine panic, in the session or in the job worker. Files are read with the limits of SPEC-ENG-004 TR-1 and the 1 GiB bound of FR-19, checked before reading; entry names are never used as paths; a thumbnail from a file is shown only through an `img` element. The job functions are covered by the loader's fuzz test extended to them (T-4). |
| TR-7 | **One implementation.** Documents and project files are written and read only in Rust (`chromavel-core`, `chromavel-io`, `chromavel-engine`). TypeScript moves bytes, schedules, and keeps the index; it holds no knowledge of the encoding beyond the record's cached fields, which the engine computes (FR-4). |
| TR-8 | **Additive protocol.** The bridge changes of section 7 are additive: `PROTOCOL_VERSION` does not change, and `just gen-types-check` passes with the regenerated types committed. The op set, the document model and the file format do not change: `SetDocumentName` resolves to the existing `SetDocumentProps` op. |
| TR-9 | **Index schema.** The index is version 1 of the database `chromavel`. Later versions upgrade in `onupgradeneeded` without losing records; a record field added later has a default. A database of a newer version than the build knows makes storage unavailable (FR-11) with the message that a newer version of Chromavel was used in this browser. |
| TR-10 | **Browsers.** Chromium and Firefox are verified on Linux (section 10) and their measured storage behavior is in KL-03. WebKit runs the same code and cannot be run on the development machine: its behavior is stated from documentation, marked unverified, and tested when CI returns (T-0215). No requirement depends on a device that is not Linux. The File System Access pickers are used only where they exist (Chromium); every flow has the download and file-input form. |
| TR-11 | **Privacy.** Projects, the index and assets stay in the browser's storage for the application's origin; nothing is sent anywhere. Files are read only after the user chose or dropped them, and written only by a command the user ran. |
| TR-12 | **Accessibility.** WCAG 2.2 AA for the home screen, the dialogs, the banner and the screens ([NFR-50](../../product/non-functional-requirements.md#accessibility)); everything is operable without a pointer, with no keyboard trap (NFR-51); controls are React Aria Components, each labeled; targets are at least 24 CSS px (NFR-54); failures are announced, routine saves are not. |
| TR-13 | **Localization.** Every user-visible string and accessible name comes from the message catalog (SPEC-EDT-010 FR-24), with plural forms where a count appears: screens, dialogs, card texts and menus, the banner, notes and warnings, the status texts, preset names and categories, the command titles, the history label `command.set_document_name`, and the messages of the new codes. Relative times and numbers use `Intl` in the negotiated locale. Design names are the user's content and are not translated. |
| TR-14 | **Size.** The editor route stays within [NFR-11](../../product/non-functional-requirements.md#loading-and-size) and the engine within NFR-10 (`just size-check`). The new-design dialog and the home screen's code are loaded with the application; the preset catalog is a JSON module of under 2 kB. |
| TR-15 | **Determinism.** `newDocument`, `rewriteDocument` and `documentSummary` give the same bytes and answers natively and in WebAssembly for the same inputs and the same source of IDs. A project file's bytes depend only on the document, the manifest, the thumbnail and the assets (SPEC-ENG-004). |

## 5. Architecture considerations

- **The engine produces and consumes project data; the frontend decides where it goes** ([frontend-architecture.md](../../architecture/frontend-architecture.md#persistence-orchestration)). This specification is the detail that section points to. The session still sees only `document.json` bytes; it never touches storage ([ADR-023](../../architecture/technical-decisions.md#adr-023-host-requests-as-a-session-outbox-and-jobs-for-imaging)).
- **The local layout mirrors the container** ([data-model.md](../../architecture/data-model.md#local-storage-browser), [ADR-008](../../architecture/technical-decisions.md#adr-008-project-file-is-a-zip-container-with-json-and-content-addressed-assets)): a stored document and content-addressed assets, so that "save to file" is packaging. Autosave rewrites one `document.json` and never an archive, which is what [TD-04](../../tasks/technical-debt.md) feared; what remains of that entry is that the whole document is written at every save (TD-03).
- **Project storage lives in the job worker.** Synchronous access handles, which make the flushed write of FR-5 possible, exist only in workers, and the job worker already owns the asset store and an instance of the engine's WebAssembly module. `packages/engine-client/src/projects/` holds the store (`store.ts`: the OPFS layout and the atomic write), the index (`index-db.ts`), the requests the worker serves (`serve.ts`, next to `jobs/serve.ts`), and the page's client (`client.ts`: `ProjectsClient`, on the `JobHost` the editor already has). Archives are built and read "by the host side that owns the asset store" (SPEC-ENG-004 section 5), which is this worker. The page reaches the index only through the worker, so every write has one path and one order.
- **Jobs stay serial, storage goes first.** The job worker runs one step at a time (SPEC-AST-001 section 5). Project requests are taken before queued engine jobs, and packing is a sequence of steps, one asset each, so that an autosave waits for a decode or one asset at most (FR-9). A second worker for storage alone was not chosen: it would need a second copy of the engine's module for the summaries, or TypeScript that reads documents.
- **`ProjectWriter`.** `chromavel_io::write_project` pulls every asset from a synchronous source inside one call. OPFS reads are asynchronous to open, so the browser needs the same writer in steps: `ProjectWriter::new` (manifest, document, thumbnail), `add_asset`, `finish`. `write_project` becomes a loop over it; the bytes do not change (FR-18). The archive is built in the worker's WebAssembly memory, which bounds its size (KL-44); a streaming writer onto a file handle is the later answer.
- **The project functions are engine code.** `newDocument`, `rewriteDocument` and `documentSummary` are functions of `chromavel_engine::jobs`, bound for the job worker by `chromavel-wasm` as `importJob` and `decodeJob` are, and tested natively. They are not host requests: the session does not ask for them; the page does, through the job worker. A new document is made by a session running `NewDocument`, so that there is one place that knows what a new design contains.
- **The index is in IndexedDB** (data-model.md), where a list with thumbnails is one read and a claim is one transaction. Preferences stay in `localStorage`, where `apps/web/src/stores/preferences.ts` keeps them; data-model.md is corrected on that point by the task that builds the index.
- **Web Locks for single-writer access** ([TD-16](../../tasks/technical-debt.md), [KL-18](../../tasks/known-limitations.md#kl-18--two-tabs-one-project)). A lock is released by the browser when its tab closes or crashes, which a flag in storage cannot promise. Taking over asks first, over `BroadcastChannel`, so that the holder can finish its save, and steals only if the holder does not answer. The save sequence of FR-8 is independent of the lock and catches what a lock cannot: a browser without the API, and a holder that kept writing. A read-only editor in the second tab was not chosen: `SessionConfig.read_only` is fixed when the session is created, and the wasm bridge creates its session without a configuration, so switching would need a protocol change for a mode that M9.5 replaces.
- **`DocumentDirty` reports content, not history.** The event planned by SPEC-ENG-003 for autosave is emitted for previews as well as commits (FR-12, open question 4): a save that falls into a drag stores the preview, and a cancelled drag would otherwise leave the stored document different from the editor's without any event to correct it; typing, whose undo bursts are interactions, would otherwise not be saved until a burst ends. The session already computes a change set for every message; the event is emitted when it is not empty.
- **The thumbnail uses export mode,** as the selection's picture does (SPEC-EDT-008 TR-10): `ExportArea::Artboard`, read back in the engine's worker and encoded with the PNG encoder the engine has. It needs the editor's canvas, so the home screen never draws one: it shows what editors stored.
- **Commands and screens.** The commands are `CommandSpec`s in `apps/web/src/commands/project-commands.ts`; the File menu is generated from the registry ([frontend-architecture.md](../../architecture/frontend-architecture.md#commands-shortcuts-and-menus)). `apps/web/src/features/projects/` holds the home screen's list and cards, the new-design dialog, `size-presets.json`, the autosave scheduler (a pure function of events and a clock, plus its effects), the lock, the file commands and the storage messages. The scheduler is not a React component and holds no document state: it reacts to an event and moves bytes.
- **Errors** follow [frontend-architecture.md](../../architecture/frontend-architecture.md#error-handling): a storage failure is a persistent banner with a download; the engine's failure dialog offers the last autosave.
- **Decisions forced:** none that needs an ADR. No crate boundary, document type, op or file format changes; the protocol gains one event, one command, one worker message and one error code, all additive. The job worker gaining project storage, the index schema, Web Locks and the save sequence are choices inside the browser host, recorded here; [OQ-17](../../architecture/open-questions.md#oq-17-browser-storage-limits) is resolved by the measurements this specification was written on.

## 6. Data structures

No document-model type changes.

The index record (`packages/engine-client/src/projects/index-db.ts`):

```ts
type ProjectRecord = {
  id: string;                       // project ID (FR-2); the key
  name: string;                     // cache of the document's name (FR-4)
  created: string;                  // RFC 3339, UTC
  modified: string;                 // RFC 3339, UTC; the last completed write of the document
  size: number;                     // bytes of document.json
  artboard: [number, number] | null; // first artboard's size, for the placeholder's proportions
  formatVersion: number;            // of the stored document
  documentId: string;               // the document's ID, to recognize a file imported twice (FR-52)
  assets: string[] | null;          // hashes of the asset table; null when the summary failed (FR-61)
  thumbnail: Blob | null;           // PNG, at most 512 px on its longer side
  thumbnailAt: string | null;       // when the thumbnail was stored (FR-34)
  saveSeq: number;                  // FR-8; starts at 0
  exported: boolean;                // ever saved to a file, or imported from one
};
```

OPFS:

```text
assets/<hash>                         SPEC-AST-001
assets/<hash>.partial                 SPEC-AST-001, while an asset is written
projects/<projectId>/document.json    FR-1
projects/<projectId>/document.json.partial   FR-5, while a document is written
projects/<projectId>/document.next.json      FR-6, only without `move`
```

The size presets (`apps/web/src/features/projects/size-presets.json`); the initial catalog:

```json
{
  "default": "presentation",
  "categories": ["social", "screen", "print"],
  "presets": [
    { "id": "square-post", "category": "social", "width": 1080, "height": 1080 },
    { "id": "portrait-post", "category": "social", "width": 1080, "height": 1350 },
    { "id": "story", "category": "social", "width": 1080, "height": 1920 },
    { "id": "wide-post", "category": "social", "width": 1200, "height": 630 },
    { "id": "presentation", "category": "screen", "width": 1920, "height": 1080 },
    { "id": "video-thumbnail", "category": "screen", "width": 1280, "height": 720 },
    { "id": "a4", "category": "print", "width": 2480, "height": 3508 },
    { "id": "us-letter", "category": "print", "width": 2550, "height": 3300 },
    { "id": "poster", "category": "print", "width": 5400, "height": 7200 },
    { "id": "business-card", "category": "print", "width": 1050, "height": 600 }
  ]
}
```

Their names are `preset.<id>` and `preset.category.<category>` in the catalog ("Square post", "Portrait post", "Story", "Wide post", "Presentation", "Video thumbnail", "A4, 300 dpi", "US Letter, 300 dpi", "Poster 18 × 24 in, 300 dpi", "Business card, 300 dpi"; "Social media", "Screen", "Print"). Print presets are pixel sizes; the document's `dpi` is not changed by a preset.

Wire additions (illustrative; the generated types are the reference):

```ts
type EngineEvent =
  | …
  | { type: "DocumentDirty"; revision: string };     // FR-12; a decimal string, as DocumentInfo.revision

type Command =
  | …
  | { type: "SetDocumentName"; name: string };       // FR-13

// Engine job functions (chromavel_engine::jobs; chromavel-wasm for the job worker)
type NewDocumentParams = { name: string; pageName: string; artboardName: string;
                           artboardSize: [number, number]; background?: Paint | null };
type DocumentSummary = { documentId: string; name: string; formatVersion: number;
                         artboard: [number, number] | null; assets: string[] };
type RewriteParams = { name?: string; newId?: boolean };
```

```rust
// chromavel-io: write_project in steps (FR-18). Illustrative.
pub struct ProjectWriter<W: Write + Seek> { /* … */ }
impl<W: Write + Seek> ProjectWriter<W> {
    pub fn new(doc: &Document, manifest: &Manifest, thumbnail: Option<&[u8]>, writer: W) -> io::Result<Self>;
    /// Hashes still to add, ascending: the referenced assets of the document.
    pub fn pending(&self) -> &[AssetHash];
    /// Adds the next pending asset, or records it as missing when `bytes` is `None`.
    pub fn add_asset(&mut self, hash: AssetHash, bytes: Option<&[u8]>) -> io::Result<()>;
    pub fn finish(self) -> io::Result<(W, WriteSummary)>;
}
```

Requests of the job worker (`ToJobs` gains `{ kind: "project"; id; request }`, `FromJobs` `{ kind: "project"; id; result }`):

```ts
type ProjectRequest =
  | { type: "list" }                                               // → ProjectRecord[]
  | { type: "get"; id: string }                                    // → ProjectRecord | null
  | { type: "create"; params: NewDocumentParams }                  // → ProjectRecord
  | { type: "read"; id: string }                                   // → { record, bytes }
  | { type: "save"; id: string; saveSeq: number; bytes: Uint8Array }   // → ProjectRecord
  | { type: "setThumbnail"; id: string; png: Uint8Array }
  | { type: "rename"; id: string; name: string }                   // → ProjectRecord
  | { type: "duplicate"; id: string; name: string }                // → ProjectRecord
  | { type: "delete"; id: string }
  | { type: "pack"; id: string; bytes?: Uint8Array }               // → { file: Uint8Array, missing: number }
  | { type: "import"; name: string; bytes: Uint8Array }            // → { record, report }
  | { type: "raw"; id: string }                                    // → Uint8Array | null (FR-23)
  | { type: "collect"; now?: string }                              // FR-61 → { assets: number, directories: number }
  | { type: "estimate" };                                          // → { usage, quota, persisted }
type ProjectError = { code: string; params?: Record<string, JsonValue>; debug?: string };
```

`pack` without `bytes` packs the stored document; with them, the document the editor holds (FR-43, FR-47).

**File-format impact: none.** The stored document is the `document.json` of SPEC-ENG-004, and files are its container. The index and the OPFS layout are not part of the file format; their compatibility is TR-9.

## 7. API or engine interfaces

All bridge additions are additive: the protocol version does not change (SPEC-ENG-003 section 6).

| Interface | Kind | Description |
| --- | --- | --- |
| `DocumentDirty { revision }` | Event | FR-12. Emitted after the view-model patches of the message that changed the document |
| `SetDocumentName { name }` | Command | FR-13. A registered command resolving to one `SetDocumentProps` op; one history step labeled `command.set_document_name`; undo restores the earlier name. Errors: `document.invalid_name`, `session.read_only`, `session.no_document` |
| `Session::render_thumbnail(max_side)` | Engine API | FR-14. Starts the export of the first artboard, scaled down to `max_side`; gives a pending readback, or nothing |
| `{ kind: "render_thumbnail"; maxSide; port }` → on `port`: `{ png? }` | Worker message | Outside `ToEngine`, taken by the worker's adapter and answered on its `MessagePort`, as `render_selection` is (SPEC-EDT-008 section 7); the PNG's bytes are transferred |
| `EngineClient.renderThumbnail(maxSide)` | Client | `Promise<Uint8Array \| null>` |
| `jobs::new_document`, `jobs::rewrite_document`, `jobs::document_summary` | Rust API | FR-15 – FR-17. Errors are the `format.*` codes of SPEC-ENG-004 |
| `newDocument`, `rewriteDocument`, `documentSummary` | Job worker functions (`chromavel-wasm`) | The same, for the job worker |
| `chromavel_io::ProjectWriter` | Rust API | FR-18, section 6; `write_project` is implemented on it |
| `ProjectPacker` (`new`, `pending`, `addAsset`, `finish`), `ProjectArchive` (`open`, `manifest`, `document`, `report`, `thumbnail`, `assets`, `asset`) | Job worker classes (`chromavel-wasm`) | FR-18, FR-19: `ProjectWriter` and `read_project` over memory |
| `ProjectRequest`, `ProjectError` | Job worker messages | Section 6 |
| `ProjectsClient` | `@chromavel/engine-client` | One method per request, rejecting with `ProjectError`; `onChanged(listener)` for FR-10 |
| `file.newDesign`, `file.openFile`, `file.saveToFile`, `file.rename`, `file.home` | Registry commands | The table of section 3 |
| `NewDesignDialog`, `ProjectGrid`, `StorageBanner`, `NoticeToasts` | `apps/web` components | FR-63, FR-55, FR-42, FR-71 |
| Test hooks (test-hooks build only): `projects.failWrites(kind \| null)`, `projects.pauseBeforeMove(on)`, `projects.paused()`, `projects.setEstimate(usage, quota)`, `projects.collect(now)`, `projects.list()`, `projects.raw(id)`, `projects.overwrite(id, bytes)`, `projects.create(name)` | `window` hooks of `apps/web/src/app/test-hooks.ts` | Fault injection for T-23 – T-25 and T-28: writes fail with `QuotaExceededError` or an I/O error; a write stops after its partial file is flushed and reports that it did; the estimate is replaced; unused assets are collected as of a given time; the records and the stored bytes are read, a stored document is replaced as damage would, and designs are stored without opening them (T-21, T-28, T-30) |

Error codes introduced:

| Code | From | When |
| --- | --- | --- |
| `document.invalid_name` | Engine (warning) | `SetDocumentName`, `rewriteDocument`: the name is empty after trimming or longer than 200 characters |
| `project.not_found` | Project store | No record of that ID |
| `project.conflict` | Project store | The save sequence does not match (FR-8) |
| `project.locked` | Page | A home-screen action on a project whose lock is held (FR-41) |
| `project.quota_exceeded` | Project store | A write failed with `QuotaExceededError` |
| `project.storage_failed` | Project store | Any other OPFS or index error, or a failed job worker; the browser's error is the debug detail |
| `project.storage_cleared` | Project store | The record of an open project is gone (FR-8) |
| `project.storage_unavailable` | Project store | OPFS or the index cannot be opened (FR-11, TR-9) |
| `project.too_large` | Project store | A project file would exceed, or exceeds, 1 GiB (FR-18, FR-19) |

Existing codes used: the `format.*` codes of SPEC-ENG-004 for files and stored documents; the `asset.*` codes of SPEC-AST-001 for "From image"; `gpu.unavailable`, `gpu.error`, `gpu.device_lost`, `font.unavailable`, `format.load_report` and the `asset.*` notices for FR-71 – FR-73. Each new code has a catalog message under `error.<code>`: "Enter a name of up to 200 characters.", "This design is not in this browser.", "This design was changed in another tab.", "This design is open in another tab.", "The browser's storage for this site is full.", "The browser could not store the design.", "This design is no longer stored in this browser. The browser's storage for this site was cleared.", "Designs can't be stored in this browser window.", and "This design is too large to save as one file in the browser."

## 8. UI requirements

The visual system is [apps/web/DESIGN.md](../../../apps/web/DESIGN.md); this section says what the controls are and how they behave.

- **Home screen.** The header and footer of SPEC-EDT-010. The main region has the heading "Your designs", the actions "New design" (primary) and "Open file…", the notes and warnings of FR-11, FR-44 and FR-46 above the list, and the grid of FR-55: a list (`ul`) of cards, each a link holding the thumbnail (decorative: empty `alt`), the name and the time, followed by its menu button (FR-57). Cards wrap to the width; the reading and tab order is the list's order. States: loading ("Loading your designs…"), empty (SPEC-EDT-010 FR-1's text with both actions), storage unavailable (FR-11, with both actions disabled). While a card's action runs (duplicate, download, delete), the card shows a busy indicator and its menu is disabled.
- **Dropping files.** While files are dragged over the home screen, it shows a drop target over the list ("Drop a .chromavel file to open it"); files of other types are refused with a toast.
- **Card menu.** A `Menu` of `packages/ui` from the button, or from the context-menu key and `Shift`+`F10` on a focused card. "Delete" is last, after a separator.
- **Rename dialog** (home screen). A modal `Dialog` with one labeled text field and "Rename" and "Cancel"; `Enter` confirms; an invalid name shows its message under the field.
- **Delete confirmation.** An `AlertDialog`: "Delete "{name}"?", "This design will be removed from this browser. This cannot be undone.", the hint of FR-60, "Delete" (destructive) and "Cancel", which has the initial focus.
- **New-design dialog.** A modal `Dialog`: the name field; the presets as a single-selection list (`ListBox`) with a section per category, moved through with the arrow keys; width and height as the number fields of `packages/ui` with the unit "px" (expressions are accepted as everywhere, the result must be a whole number in range); "From image…" as a button that opens the file picker and shows "Reading the image…" while the import runs; "Create" and "Cancel". `Enter` in a field creates when "Create" is enabled. Focus starts in the name field with its text selected.
- **Editor title.** FR-25. The field has the accessible name "Design name" and is as wide as the header allows.
- **Status bar.** The save state of FR-33 next to the engine status; "Changes not saved" has a warning icon and the color of warnings.
- **Storage banner.** FR-42: a bar between the menu bar and the canvas row, `role="alert"`, with the message, the reason, and its two buttons. It does not cover the canvas and cannot be closed. The nearly-full warning (FR-44) is a bar of the same form with the role `status` and a "Dismiss" button, shown once per session of the tab.
- **Screens.** "Design not found" (FR-22), "This design can't be opened" (FR-23) and "This design is open in another tab" (FR-37) use the screen layout of SPEC-EDT-010's not-found screen: a level-1 heading that takes focus, an explanation, and the actions as buttons or links. The document title names each.
- **Lost lock.** FR-39: an `AlertDialog` that `Escape` and clicks outside do not close; "Download a copy" keeps it open and shows the download's toast.
- **Engine failure.** FR-69 adds one paragraph to the dialog of SPEC-EDT-010 FR-29; its buttons are unchanged.
- **Save to file.** In Chromium the browser's save dialog; elsewhere the browser's download. While the file is built, the status bar shows "Preparing the file…" with a busy indicator announced politely; the result is a toast (FR-47) or the error's message.
- **Notices.** FR-71 – FR-73 are toasts in the existing region. The canvas message of FR-72 is inside the canvas host, announced through its live region, with "Reload" focusable.
- **Announcements.** Announced politely: "Design created", "Renamed to {name}", "Duplicated as {name}", "Deleted {name}", "Saved to {file}", the import's result. Announced assertively: the storage banner, the lost-lock dialog, the engine failure.
- **Keyboard.** `Mod`+`O` and `Mod`+`S` as the table of section 3; both prevent the browser's own action (opening a file, saving the page) in Chromium and Firefox (T-29). `Tab` moves through the home screen's actions and cards; `Enter` opens a card; the card's menu opens with `Enter` or `Space` on its button. F6 cycles the landmarks (SPEC-EDT-010 FR-12).
- **Localization.** TR-13. Layout uses logical properties; the grid mirrors in right-to-left interfaces.
- **Safari** (documentation only, unverified): no file pickers of the File System Access API, so the download and file-input forms apply; storage that scripts wrote is removed after seven days without a visit unless the site is installed, which the note of FR-46 covers.

## 9. Edge cases

| Case | Expected behavior |
| --- | --- |
| The tab is closed or crashes between a change and its save | The stored document is the last completed save: at most 5 s of changes plus a running save are lost (FR-28). The browser asks before closing while a change is unsaved (FR-32) |
| The tab is killed while a document is written | `document.json` is the previous version; the `.partial` file is ignored and overwritten later (FR-5). The record may show a `saveSeq` one ahead and an older modification time, which is harmless |
| The tab is killed between the write and the record's update | The stored document is the new version; the record's name, size and time are those of the previous save until the next one. Opening reads the document, not the record |
| A save falls into a drag or into typing | The preview is stored (FR-29); the commit or cancellation is saved after it |
| Undo back to the saved state | It is a change: a save runs and stores the same content again |
| A change arrives while the page is hidden | Saved at once (FR-31), since hidden pages may be discarded |
| Storage quota is exceeded during a save | The previous `document.json` is intact; banner with the reason and "Download a copy" (FR-42); the save is tried again at the next change |
| Storage quota is exceeded while an image is imported | The import fails with `asset.storage_failed` as SPEC-EDT-004 FR-24 has it; the nearly-full estimate is read again (FR-44) |
| The user clears the site's data while an editor is open | The next save fails with `project.storage_cleared` or `project.storage_failed`; the banner offers the download; images whose files are gone are counted in it (FR-43) and show the missing-image icon after a reload |
| The browser evicted storage between visits | The home screen is empty; the note of FR-46 was the warning. Nothing can be recovered ([KL-03](../../tasks/known-limitations.md#kl-03--browser-storage-is-not-a-backup)) |
| The record exists but `document.json` does not | "This design can't be opened" without a download (FR-23); the card stays, so that the user can delete it |
| `document.json` is not valid, or of a newer format version | FR-23, with "Download the stored data"; nothing is overwritten |
| A stored document of an older format version | Opened through the migrations (`LoadDocument` with the record's version); the next save writes the current version; the notice of FR-24 says it was migrated |
| The second tab opens a project while the first is saving | "Open here" waits for the first tab's save (FR-38); after 2 s it steals, and the first tab's running save either completes before the second reads, or fails its claim later (FR-8) |
| The first tab is frozen or its page is in the back/forward cache | It cannot answer `release`; the lock is stolen after 2 s. When it wakes, its lock request has rejected and it shows the dialog of FR-39 |
| Two tabs take the lock at the same moment | The browser grants one; the other sees FR-37 |
| A project is deleted in one tab while another tab's home screen shows it | The list reloads (FR-10); a click on a card that is gone shows "Design not found" |
| Deleting, renaming or duplicating a project that is open in an editor | Refused with `project.locked` (FR-41) |
| Duplicate of a project whose name is at the length limit | The name is shortened so that " copy" fits |
| Several designs with the same name | Allowed; cards are told apart by picture and time |
| A name with only white space, or over 200 characters | Refused with `document.invalid_name` (FR-13), in the editor's title and in the rename dialog alike |
| The same file is imported twice | Two projects; the second gets a new `DocumentId` (FR-52) |
| A file with missing or damaged assets | Imported; the toast names the count, the images show the missing-image icon (FR-53, FR-74) |
| A file that is not a project, is damaged, exceeds a limit or is of a newer version | Not imported; a message with the file's name and the reason (FR-53) |
| A file over 1 GiB, or a project whose file would be | Refused with `project.too_large` (KL-44) |
| A `.chromavel` file dropped on the editor's canvas | Not an image: the existing message for unsupported files (SPEC-EDT-004 FR-24). Files are opened from the home screen and the File menu |
| The save picker is cancelled | Nothing happens, no message |
| Writing through a kept file handle fails (the file was moved, permission was withdrawn) | The handle is forgotten and the picker opens (FR-48) |
| "From image…" with an image over 16,384 px on a side | The artboard is scaled to the limit and the image fits it (FR-67); the downscale notice of SPEC-AST-001 FR-6 still applies above the working limit |
| "From image…", then the editor is closed before `ImportImage` ran | The project exists with an empty artboard of the image's size; the image is in the store and is collected later if unused (FR-61) |
| Undo after "From image…" | Removes the placed image, as after "Place image…"; the artboard stays |
| A document without an artboard | No thumbnail (FR-14): the card shows a square placeholder |
| An asset undone out of the document and collected | An import that was undone is not in the asset table; if it stays undone for more than 24 h in one session while a home screen in another tab collects, redoing it shows the missing-image icon. Importing the file again restores it |
| A copied image whose design was deleted | The clipboard's fragment names an asset that is collected 24 h after it was stored; pasting later leaves the image out (SPEC-EDT-008 FR-11) |
| The job worker fails to load | Every storage request fails with `project.storage_failed`: the home screen says so, and an open editor shows the banner; "Download a copy" is not possible then and says so |
| The engine fails on the home screen | The failure dialog without the line about a design |
| IndexedDB of a newer schema version | Storage unavailable with its own message (TR-9) |
| 200 or more projects | All listed (TR-5); no paging |
| Read-only session | Not used by this specification; `SetDocumentName` is refused there (FR-13) |
| Remote transactions (later milestones) | Mark the document dirty like local ones (FR-12) |

## 10. Testing scenarios

Engine tests are in `crates/chromavel-engine/src/session/` and `crates/chromavel-engine/src/jobs.rs` unless stated otherwise; `chromavel-io` tests next to the container. The project store's unit tests run in Vitest against an in-memory OPFS (a fake of the directory and file handles with synchronous access handles and an optional `move`, in `packages/engine-client/src/projects/testing.ts`) and `fake-indexeddb`. Web unit and component tests run with a mock `ProjectsClient` and a mock engine client. End-to-end tests run against the real engine and the browser's real storage in Chromium and Firefox on Linux, and in WebKit when CI returns: `apps/web/e2e/projects.spec.ts`, `autosave.spec.ts`, `project-files.spec.ts` and `project-storage.spec.ts`, each test in a fresh browser context, which is a new profile.

| ID | Level | Scenario | Covers |
| --- | --- | --- | --- |
| T-1 | Session | `DocumentDirty`: one event with the document's revision after a command that changes the document, after `Undo`, `Redo` and an applied remote transaction, after a preview, a replaced preview, a commit and a cancellation; none after `NewDocument`, `LoadDocument`, `Select`, viewport commands, `SetTool`, queries and rejected commands; at most one per message, after the patches; the wire form | FR-12 |
| T-2 | Session | `SetDocumentName`: the name in `DocumentInfo`, one history step with its label, undo and redo; trimming; an empty name, 201 characters and the same name; `session.read_only`, `session.no_document`; the op is `SetDocumentProps` | FR-13, TR-8 |
| T-3 | Unit (Rust) | `new_document` equals `NewDocument` followed by `SerializeDocument` for the same parameters and IDs; `document_summary` on the version 1 fixture and on documents with and without artboards and assets; `rewrite_document`: the name, a new ID, both, neither (bytes semantically equal, SPEC-ENG-004 FR-5), unknown data kept, an older version migrated; `document.invalid_name` | FR-15 – FR-17, TR-15 |
| T-4 | Unit and fuzz (Rust, release) | `ProjectWriter` gives the bytes of `write_project` for documents with no, one and many assets, with missing assets and with a thumbnail; `write_project`'s own tests still pass. The loader fuzz test (SPEC-ENG-004 T-10) also drives `document_summary`, `rewrite_document` and the archive reader with arbitrary and mutated bytes: no panic, only `format.*` codes | FR-18, FR-19, TR-6 |
| T-5 | Golden (engine, GPU) | `Session::render_thumbnail`: an artboard of 1,920 × 1,080 with a background, shapes and a text gives a PNG of 512 × 288 that matches its reference; an artboard smaller than the limit is not enlarged; no artboard and no renderer give nothing | FR-14 |
| T-6 | Unit (engine-client) | The atomic write: a write, then a read, gives the bytes; a write that fails at each step (opening the partial file, writing, flushing, moving) leaves the previous document readable and reports the failure; a leftover `.partial` is ignored and overwritten; without `move`: the `document.next.json` protocol, with a stop after each of its steps and both recoveries of FR-6 | FR-5, FR-6, TR-3, FR-70 |
| T-7 | Unit (engine-client) | The index and the order of FR-7: create, get, list sorted by modification time, delete; a failure between the document and the record on create leaves no record; a failure after the record on delete leaves a directory that `collect` removes; a database of a newer version gives `project.storage_unavailable` | FR-3, FR-7, FR-11, TR-9 |
| T-8 | Unit (engine-client) | The save sequence: a save with the current `saveSeq` writes and returns the next; a second writer with the old value fails with `project.conflict` and writes nothing; rename and duplicate claim; a missing record gives `project.storage_cleared`; `QuotaExceededError` gives `project.quota_exceeded` and other errors `project.storage_failed`, the previous document intact each time; the record's cached fields come from `documentSummary` | FR-4, FR-8, FR-29 |
| T-9 | Unit (engine-client) | The worker's order: a project request posted behind queued engine jobs is served before them and after the running one; `pack` adds one asset per step and a save posted during a pack is served between two assets; the `changed` broadcast after each write | FR-9, FR-10 |
| T-10 | Unit (engine-client) | Rename, duplicate (new project ID, new `DocumentId`, the name, shared assets, `exported: false`), delete, `raw`, and `collect`: unreferenced assets older than 24 h are deleted, younger ones and referenced ones are kept, old `.partial` files and orphaned directories are deleted, and nothing is deleted from the store when a record's `assets` is `null` | FR-58 – FR-61 |
| T-11 | Unit (engine-client) | Import and pack with the real WebAssembly module in Node: the version 1 fixture is imported (assets stored, record fields, the report), packed again and read by `read_project`; importing it twice gives two `DocumentId`s; a damaged file, a non-project and a too-new file give their `format.*` codes and store nothing; the 1 GiB bound with a lowered limit | FR-18, FR-19, FR-52, FR-53 |
| T-12 | Unit (web) | The autosave scheduler with a fake clock: a save 1 s after the last event; continuous events save at 5 s; one save at a time, with the follow-up rule of FR-30; the immediate saves of FR-31; no save after a lost lock or a conflict; the retry after a failure at the next event and on "Try again"; the unsaved state that drives FR-32 and FR-33; the thumbnail rule of FR-34 | FR-28 – FR-34, TR-1 |
| T-13 | Unit (web) | The lock with a fake `navigator.locks` and `BroadcastChannel`: taken when free; held gives the "open in another tab" state; "Open here" posts `release`, waits, then steals; the holder saves, releases and reports the loss; `AbortError` reports the loss; without `navigator.locks` the editor opens and relies on FR-40 | FR-36 – FR-40 |
| T-14 | Unit (web) | File names (FR-49) for ordinary, empty, long and forbidden-character names; the commands of section 3 against the registry with their enabled rules and shortcuts, and the File menu's order on both screens; the shortcut map's test of SPEC-EDT-008 T-17 with the two new rows | FR-49, section 3 |
| T-15 | Component | The home screen with a mock client: loading, empty, a list in order with names, relative times and placeholders; the card menu's items; rename with validation; delete with its confirmation and hint; duplicate; a locked project refuses with its message; the notes of FR-11, FR-44 and FR-46 with their counts; a `changed` message reloads; dropped files are imported | FR-41, FR-44, FR-46, FR-55 – FR-62 |
| T-16 | Component | The new-design dialog: every preset of the data file is listed under its category with its name and size, and a preset added by the test appears without a change to the component; choosing fills the fields; editing selects "Custom"; values of 0, 16,385, 1.5 and text are invalid and disable "Create"; "Create" sends the parameters; a failure stays in the dialog; "From image…" with a mock import: the artboard size, the clamp above 16,384, the name from the file, and the handed-over `ImportImage` | FR-63 – FR-67 |
| T-17 | Component | The editor with mock clients: the loading state; not found for a bad ID and a missing record; "can't be opened" for a missing document, `format.corrupt` and `format.too_new` with both versions, with the raw download; the load report's notice; the title's rename with `Enter`, `Escape` and a rejected name; the storage banner on a failed save, gone after a successful one; the lost-lock dialog; the engine failure dialog's line with and without a save time; the `beforeunload` handler only while unsaved | FR-20 – FR-25, FR-32, FR-39, FR-42, FR-69 |
| T-18 | Component | Notices: a `Notice` becomes a toast with its message, once per 10 s for the same code and parameters; warnings stay, information closes; the canvas message for `gpu.unavailable` and `gpu.error`; the counts of FR-73 when `missingAssets` and `missingFonts` grow | FR-71 – FR-73 |
| T-19 | Golden (renderer) | The placeholder of a missing image carries the icon, at a large and a small node size and in export; a loading image's placeholder is plain; the golden scene with a missing asset is updated | FR-74 |
| T-20 | End-to-end (`projects.spec.ts`) | The J3 journey: create a design from the dialog, draw two shapes and a text, wait for "All changes saved", close the page; open a new page in the same context: the home screen lists the design with a thumbnail image and "Edited …"; open it: `SerializeDocument` equals the bytes read before closing, and the canvas capture is the same; the history is empty | US-1, US-3, FR-20, FR-27 – FR-29, FR-34, FR-55 |
| T-21 | End-to-end (`projects.spec.ts`) | Rename from the home screen and from the editor's title (both show in the list and in the reopened document, and the editor's is undone by one undo), duplicate (the copy opens with the same content and a different `DocumentInfo.id`), delete with confirmation (gone from the list and from OPFS, its unused asset collected by `projects.collect` with a time 25 h ahead and kept with a time 23 h ahead); "Design not found" for an unknown ID | FR-13, FR-22, FR-25, FR-58 – FR-61 |
| T-22 | End-to-end (`projects.spec.ts`) | New design: each preset creates an artboard of its size (`DocumentInfo.artboards`); a custom size; invalid sizes cannot be created; "From image…" with a 1,600 × 900 PNG: the artboard is 1,600 × 900 and the image node's bounds equal it (`GetNodeProps`), one undo removes the image | FR-63 – FR-67 |
| T-23 | End-to-end (`autosave.spec.ts`) | Killing the tab during a save: with `projects.pauseBeforeMove`, change the document, wait until the write reports that its partial file is flushed, close the page; reopen: the document equals the version before the change, the list shows it, and the next change saves normally. And closing at an arbitrary moment: after a change and 6 s, closing without waiting for the status loses nothing; closing 200 ms after a change loses at most that change | FR-5, FR-28, FR-70, TR-1, TR-3 |
| T-24 | End-to-end (`project-storage.spec.ts`) | Quota exceeded: with `projects.failWrites("quota")`, a change shows the banner with the quota message and "Changes not saved"; "Download a copy" downloads a file that `chromavel validate` accepts and that holds the change; the stored document is the earlier version; after `failWrites(null)` the next change saves and the banner goes. The same with an I/O failure. With `projects.setEstimate` at 95%, the home screen and the editor show the nearly-full warning | FR-42 – FR-44 |
| T-25 | End-to-end (`project-storage.spec.ts`) | Two tabs: the project is open in page A; page B of the same context shows "This design is open in another tab"; "Open here" loads it in B with A's last change, and A shows the lost-lock dialog; a change forced into A afterwards (through the test hooks, behind the dialog) writes nothing: the stored document is B's; A's "Download a copy" works. With `navigator.locks` removed in both pages, B opens, and A's next save fails its claim and shows the dialog. From B's home screen, delete and rename of the project open in A are refused | FR-36 – FR-41 |
| T-26 | End-to-end (`project-files.spec.ts`) | The file round trip: in context A, a design with shapes, a text and an image is saved to a file (in Chromium through a stubbed `showSaveFilePicker` and through the download; in Firefox through the download); the test runs `chromavel validate` on the file (exit 0, no missing assets) and `chromavel render`, whose PNG matches the editor's capture within the golden tolerance; in a fresh context B the file is opened from the home screen and shows the same document and image. `tests/fixtures/format/v1/all-kinds.chromavel`, written by the CLI's tests, is opened in the browser and its document equals the fixture's after migration. A second save in Chromium writes the kept handle without a picker | FR-47 – FR-54, US-5, US-11 |
| T-27 | End-to-end (`project-files.spec.ts`) | Files that cannot be opened: a text file renamed to `.chromavel`, a truncated project file and one with `format_version` 999 each give their message and no project; a file with a missing asset imports with its toast and shows the icon | FR-53, FR-74, TR-6 |
| T-28 | End-to-end (`autosave.spec.ts`) | Recovery: with the test hooks' deliberate panic while a design is open, the failure dialog names the last save time; "Reload" opens the design as last saved. A stored document replaced by garbage through the test hooks shows "This design can't be opened" and downloads the stored data | FR-23, FR-69 |
| T-29 | End-to-end, keyboard only, and accessibility (`projects.spec.ts`) | Without a pointer: create a design from the dialog (arrow keys through the presets, the custom fields), return to the home screen from the File menu, open the card's menu, rename, duplicate, download and delete; `Mod`+`O` and `Mod`+`S` run their commands and the browser does nothing of its own. axe finds no violation on the home screen with projects, the new-design dialog, the rename and delete dialogs, the three screens, the storage banner and the lost-lock dialog; the pseudo-locale test covers the home screen, the dialog and the banner | TR-12, TR-13, US-10 |
| T-30 | Performance (Chromium, `autosave.spec.ts`; Rust, release) | With a stored 500-node document: the time from navigation to the first complete frame (NFR-14, reported and held to 2 s on the development machine); during ten saves triggered by changes, the longest main-thread task (Long Tasks API and an animation-frame probe): none over 50 ms, no missed frame; input-to-frame latency during an 8 s drag that spans a save, within NFR-02; the home screen with 200 records within 500 ms. In `tests/input_perf.rs`: `SerializeDocument` of the 500-node document, mean at most 5 ms | TR-2, TR-4, TR-5 |

## 11. Acceptance criteria

The first five are the milestone's.

- [x] Closing the tab at any moment loses at most the autosave interval: a change is saved within 5 s without any action, and the stored document after a close is the last completed save (T-12, T-20, T-23). *Verified by T-12 (unit) and T-20, T-23 in Chromium and Firefox: a page closed while its write was stopped before the move reopens with the version before it, a close six seconds after a change loses nothing, and one 200 ms after a change loses at most that change.*
- [x] A crash during save leaves the previous version intact (T-6, T-23). *Verified by T-6 (unit, a write stopped at every step, with and without `move`) and T-23 in Chromium and Firefox.*
- [x] A project exported to a file opens in another browser profile and in the CLI (T-26). *Verified by T-26 in Chromium (the save picker and the download) and Firefox (the download): the file opens in a fresh browser context, `chromavel validate` accepts it with its image, and `chromavel render` matches the editor's export within the cross-backend tolerance.*
- [x] Storage errors are shown with a way to download the project (T-17, T-24). *Verified by T-17 (unit) and T-24 in Chromium and Firefox, for a full quota and an I/O failure: the downloaded copy holds the unsaved change and `chromavel validate` accepts it.*
- [x] Opening the same project in two tabs cannot silently overwrite work (T-8, T-13, T-25). *Verified by T-8, T-13 (unit) and T-25 in Chromium and Firefox, with and without `navigator.locks`, and with the home screen's refusals.*
- [x] The home screen lists stored designs with thumbnails and times, and designs can be renamed, duplicated, deleted and downloaded (T-15, T-20, T-21). *Verified by T-15 (unit) and T-20, T-21 in Chromium and Firefox.*
- [x] A design can be created from every preset, from custom dimensions and from an image that covers its artboard (T-16, T-22). *Verified by T-16 (unit) and T-22 in Chromium and Firefox.*
- [x] A file written by the command-line tool opens in the browser, and files that cannot be read are refused with a message and never crash (T-4, T-11, T-26, T-27). *Verified by T-4 (fuzz), T-11 and T-26, T-27 in Chromium and Firefox: the CLI's version 1 fixture opens and equals the CLI's own migration of it; a text file, a truncated file ("It is not a Chromavel design.": without the end of the archive there is no ZIP to read) and a file of format version 999 give their messages and store nothing.*
- [x] After the engine stops, reloading opens the design from its last autosave (T-28). *Verified by T-28 in Chromium and Firefox.*
- [x] Unused assets are removed, and never one that a project names or that is younger than 24 h (T-10, T-21). *Verified by T-10 (unit) and T-21 in Chromium and Firefox.*
- [x] Autosave causes no main-thread task over 50 ms and no missed frame with 500 nodes, and the stored document opens within NFR-14's 2 s on the largest available document (T-30; the reference document with T-0091). *Verified by T-30 in Chromium on the development machine (radv): the first complete frame of a stored 500-node design 253 ms after navigation; no long task and no missed frame in 613 frames during ten saves; input to frame p95 17.9 ms plus one refresh during an 8 s pan across a save; 200 designs listed in 220 ms; `SerializeDocument` of 500 nodes 1.5 ms natively. The reference document is measured with T-0091.*
- [x] Engine notices are shown, the canvas says when it cannot draw, and a missing image carries its icon (T-18, T-19, T-27; lifts KL-27 and KL-21). *Verified by T-18 (unit), T-19 (golden) and T-27 in Chromium and Firefox, where the opened file's missing image is drawn with the icon as `chromavel render` draws it.*
- [x] Everything is operable by keyboard, has no axe violation and no string outside the catalog (T-29). *Verified by T-29 and the pseudo-locale test in Chromium; Firefox runs the keyboard paths, and its axe runs are skipped because axe-core crashes its content process (TD-28).*
- [x] The interface parses no document and no project file: bytes are opaque to it (TR-7, checked by reading `features/projects` and `engine-client/src/projects`). *Verified by reading: the only `JSON.parse` in those folders and in `apps/web/src/editor` is the test fake of `projects/testing.ts`, which no build uses.*
- [ ] The flows run in Chromium, Firefox and WebKit (T-20 – T-29; WebKit when CI returns, T-0215). *Verified in Chromium and Firefox; WebKit cannot be launched on the development machine (Playwright's system libraries are missing) and runs again with CI (T-0215).*

## 12. Dependencies

| Kind | Item |
| --- | --- |
| Requires | [SPEC-ENG-004](../engine/project-file-format.md) (the container, `document.json`, `LoadDocument`, `SerializeDocument`, migrations and limits; M2.8), [SPEC-AST-001](../assets/local-asset-store.md) (the asset store, the job worker, `ImportImage`; M2.5), [SPEC-ENG-003](../engine/engine-bridge.md) (events, commands, `DocumentInfo`; M2.3), [SPEC-EDT-010](application-shell.md) (routes, screens, registry, dialogs, toasts; M1.5), [SPEC-EDT-008](clipboard-shortcuts-and-context-menus.md) (the shortcut map, the picture's readback path; M3.10), [SPEC-RND-001](../rendering/compositor.md) (export mode, the image producer's placeholder), [SPEC-EDT-004](creation-tools.md) (image placement and its messages) |
| Requires (decisions) | [OQ-17](../../architecture/open-questions.md#oq-17-browser-storage-limits), resolved with this specification; [ADR-012](../../architecture/technical-decisions.md#adr-012-the-mvp-is-local-first-with-no-backend), ADR-008, ADR-023 |
| Third-party libraries | None new in the product. Development only: `fake-indexeddb` (an in-memory IndexedDB for Vitest; Apache-2.0, on the allow-list of `deny.toml`; not in any build), which must pass the dependency checklist when it is added; the in-memory OPFS is written in the repository |
| Enables | M3.12 (export from an open project), M3.14 (pages and artboards in stored projects), M6.3 (cloud projects reuse the stored document and the index's shape), T-0090 (the MVP journeys end to end), J3 |

## 13. Implementation checklist

Tasks in the [backlog](../../tasks/backlog.md): this specification is T-0065; T-0080 is split into T-0231 (steps 1 – 3, the engine), T-0232 (steps 4 – 6, the project store), T-0233 (steps 7 – 9, the editor on stored projects with autosave), T-0234 (steps 10 – 11, two tabs, storage failures and recovery), T-0235 (steps 12 – 13, files), T-0236 (steps 14 – 15, the home screen), T-0237 (step 16, the new-design dialog) and T-0238 (steps 19 – 20, the browser tests and closing). Steps 17 and 18 are the existing T-0176 and T-0206.

- [x] 1. `DocumentDirty` (T-1) and `SetDocumentName` with its history label and error code (T-2); the wire types and the generated types; SPEC-ENG-003's tables updated.
- [x] 2. `jobs::new_document`, `jobs::rewrite_document` and `jobs::document_summary` (T-3); `chromavel_io::ProjectWriter` with `write_project` on it (T-4); the job worker's functions and the `ProjectPacker` and `ProjectArchive` classes in `chromavel-wasm`, with the fuzz test extended (T-4).
- [x] 3. `Session::render_thumbnail`, the `render_thumbnail` worker message and `EngineClient.renderThumbnail` (T-5). Steps 1 – 3 done in [T-0231](../../tasks/backlog.md).
- [x] 4. `packages/engine-client/src/projects`: the in-memory OPFS for tests and `fake-indexeddb`; the store with the atomic write and its fallback (T-6); the index and the order of create and delete (T-7).
- [x] 5. The save sequence, the error mapping and the summary at every write (T-8); the requests in the job worker with their priority and the stepped pack; `ProjectsClient` and the `changed` channel (T-9).
- [x] 6. Rename, duplicate, delete, raw data and the collection of unused assets (T-10); import and pack with the real module (T-11); the test hooks' fault injection in the job worker (the `window` hooks come with the editor in T-0233). Steps 4 – 6 done in [T-0232](../../tasks/backlog.md).
- [x] 7. The editor opens a stored project by its route: reading, `LoadDocument`, the loading state, "Design not found" and "This design can't be opened" with the raw download, the load report's notice (the editor's part of T-17). `file.newDesign` creates a stored project of the default size at once, so that the editor is reachable until step 16; the end-to-end helpers open designs that way.
- [x] 8. The autosave scheduler and its effects: saves, immediate saves, `beforeunload`, the status bar's state, the thumbnail (T-12).
- [x] 9. The title's rename and `file.rename`, `file.home`; leaving the editor (T-14 in part, T-17). Steps 7 – 9 done in [T-0233](../../tasks/backlog.md), with the `window` test hooks of section 7; the lock's part of leaving (FR-26) comes with step 10, and a conflict shows "Changes not saved" until its dialog does.
- [x] 10. The project lock: the "open in another tab" screen, "Open here", the lost-lock dialog, the conflict as a lost lock (T-13).
- [x] 11. The storage banner and "Download a copy"; the nearly-full warning; the failure dialog's line about the last save (T-17). Steps 10 – 11 done in [T-0234](../../tasks/backlog.md), with `project-storage.spec.ts` begun (T-24's banner and T-25's two tabs); the home screen's warning and refusals come with steps 14 – 15.
- [x] 12. `file.saveToFile` with the picker, the kept handle and the download; file names (T-14).
- [x] 13. `file.openFile` on both screens with the picker and the file input, import messages (T-11's messages in the interface); the File menu's order (T-14). Steps 12 – 13 done in [T-0235](../../tasks/backlog.md), with `project-files.spec.ts` begun (T-26 without the command-line tool, T-27's file that is not a project); dropping files on the home screen comes with step 14.
- [x] 14. The home screen: the list, cards, relative times, loading and empty states, refresh from other tabs, dropped files (T-15).
- [x] 15. The card menu: rename, duplicate, download, delete; the refusals for locked projects; the persistence request, the notes of FR-11 and FR-46 and the storage in use; collecting unused assets when idle (T-15). Steps 14 – 15 done in [T-0236](../../tasks/backlog.md); the home screen's end-to-end tests come with step 19.
- [x] 16. The new-design dialog with `size-presets.json`, the custom size and "From image…" (T-16).
- [x] 17. Engine notices as toasts, the canvas message, the missing counts (T-18; T-0176; lifts KL-27).
- [x] 18. The missing-image icon in the image producer, with its golden scene (T-19; T-0206; lifts KL-21).
- [x] 19. `apps/web/e2e/projects.spec.ts`, `autosave.spec.ts`, `project-files.spec.ts` and `project-storage.spec.ts` (T-20 – T-30), with the pseudo-locale test extended.
- [x] 20. Verify the acceptance criteria; confirm the per-browser table of KL-03 against what the tests observed; update this specification's status, the milestone, the feature inventory, SPEC-EDT-010 (FR-1 – FR-3), SPEC-EDT-008's shortcut map, data-model.md (preferences), the limitations (KL-03, KL-18, KL-21, KL-27, KL-44, KL-45) and debt registers (TD-04, TD-16), `CLAUDE.md` and the command table (`just test-e2e` gains the four files; `just test-rust` gains T-4's fuzz and T-30's time; `just test-golden` gains T-5 and T-19).

## Open questions

All are resolved; none blocks implementation.

| # | Question | Needed by | Resolution |
| --- | --- | --- | --- |
| 1 | What do browsers give a local-first application: quota, persistence, OPFS in workers, atomic replacement, locks ([OQ-17](../../architecture/open-questions.md#oq-17-browser-storage-limits))? | Step 4 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): measured in Chromium and Firefox on Linux; the numbers are in OQ-17 and the table of [KL-03](../../tasks/known-limitations.md#kl-03--browser-storage-is-not-a-backup). Both have synchronous access handles in workers, a `move` that replaces, Web Locks with `ifAvailable` and `steal`, and `BroadcastChannel`; this design uses exactly those. Safari is stated from documentation and verified when CI returns |
| 2 | How is a save made atomic in OPFS? | Step 4 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): a flushed `.partial` file moved onto `document.json` (FR-5), measured to replace in both browsers. Where `move` is missing, a complete second copy is written first (FR-6) rather than refusing to store: it costs one more write and is tested against the in-memory OPFS |
| 3 | A lock or last-writer detection for two tabs? | Step 10 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): both. A Web Lock held while the project is open, taken over on request and by `steal`; and a save sequence claimed in the index before every write (FR-8), which holds without the API. The second tab gets a screen with "Open here", not a read-only editor, which would need a bridge change |
| 4 | When is `DocumentDirty` emitted: for committed changes only, or for previews too? | Step 1 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): whenever the document's content changed, previews included (FR-12). With commits only, a save that fell into a drag later cancelled would leave a wrong stored document with no event to correct it, and typing would not be saved until its undo burst ended. The event's `revision` is a string, as `DocumentInfo.revision` is; SPEC-ENG-003 had planned a number |
| 5 | Which autosave timing meets NFR-60 ("≤ 5 s after the last change, debounced")? | Step 8 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): 1 s after the last change and at most 5 s after the first unsaved one (FR-28), so that continuous editing is also saved every 5 s; immediately when the page is hidden or left |
| 6 | Where does project storage run, given that "packaging runs in a job worker"? | Step 4 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): all of it in the existing job worker (section 5), with storage requests ahead of queued jobs and archives built one asset per step, so that a save waits for one step at most |
| 7 | Is the project ID the document's ID? | Step 4 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no. The project ID is local to the browser (FR-2); a file opened twice gives two projects, and the second document gets a new `DocumentId` so that IDs stay unique in one browser |
| 8 | How is a new project's document made without an editor session, and how are stored documents renamed and duplicated from the home screen? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): by engine functions in the job worker (`newDocument`, `rewriteDocument`), so that TypeScript never writes a document; the document's name stays the one source of truth |
| 9 | How does "From image" place the image so that it fills the artboard? | Step 16 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): the artboard takes the image's pixel size and the editor submits the existing `ImportImage` without a target; `placement` in `session/imports.rs` then gives a scale of 1 and the artboard's center, an exact fill, read in the code. It is one undoable step, like "Place image…". No second placement rule is added |
| 10 | Which sizes are in the preset catalog, and do print presets set the resolution? | Step 16 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): the ten generic presets of section 6, none named after a product; print sizes are pixel sizes at 300 dpi and do not change the document's `dpi`. The custom size is whole pixels from 1 to 16,384 (NFR-34) |
| 11 | When is persistent storage requested? | Step 15 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): at the first creation or import, inside the user's action, without waiting (FR-45): Firefox asks the user and leaves the promise pending, Chromium answers at once from its own heuristics. Never on load |
| 12 | When are unused assets collected, without removing one another tab is about to use? | Step 6 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): on the home screen when idle and after a deletion, only files that no record names and that are older than 24 h (FR-61). A record names every entry of its document's asset table, which keeps images that undo can bring back. The one gap left is in section 9 (an import undone for more than a day) |
| 13 | Does "Save to file" keep its file? | Step 12 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): for the editor session, where the browser gave a handle (FR-48); it is not stored, and a file opened with "Open file…" is imported, not edited in place. Saving back into opened files needs stored handles and permission prompts and is left for later |
| 14 | Is per-project interface state (expanded layers, last-used styles) stored with the project? | Step 20 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): not in this milestone. The record holds project data only; [KL-32](../../tasks/known-limitations.md#kl-32--the-layers-panel-forgets-which-groups-were-open) and [KL-36](../../tasks/known-limitations.md#kl-36--the-last-used-style-is-forgotten-when-the-page-reloads) stay, without a date |
| 15 | Are working copies of oversized images persisted between sessions (SPEC-AST-001 open question 2)? | Step 7 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): no. They are derived again at each decode; a cache is added if T-0091 measures NFR-14 failing because of them |
| 16 | Are T-0176 and T-0206 part of this specification? | Step 17 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): yes, as FR-71 – FR-74 and steps 17 and 18, under their existing task IDs: reopened projects and imported files are where missing images and notices are first met |
| 17 | How large may a project file be in the browser? | Step 2 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): 1 GiB, because the archive is built and read in the job worker's WebAssembly memory (KL-44). The command-line tool has the limits of SPEC-ENG-004 only |
| 18 | How is quota exhaustion tested? | Step 6 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16): by fault injection in the project store (a test-hooks switch that makes writes fail with `QuotaExceededError`), not by filling a disk |
| 19 | What can be said about Safari? | Step 20 | Resolved 2026-12-19 (maintainer's standing instruction, 2026-12-16) as far as it can be: its behavior is taken from documentation and marked unverified in KL-03; the same code runs there, with the fallbacks of FR-6 and the download forms. It is verified when CI returns (T-0215); the last acceptance criterion stays open until then |

## Change log

| Date | Change |
| --- | --- |
| 2026-12-21 | [SPEC-EDT-012](artboards-and-pages.md) (T-0264, M3.14): the new-design dialog stays one page with one artboard (its open question 19) and gives its size chooser to the "Add artboard…" dialog; the thumbnail and the summary stay the first artboard of the first page whatever page is active (FR-14, FR-17; its FR-50); `LoadDocument` makes the first page active. The out-of-scope note points there |
| 2026-12-20 | Implemented (T-0238): steps 19 and 20, the browser tests of T-20 – T-30 and the acceptance criteria verified but WebKit's, which waits for CI (T-0215). Changed while building, under the maintainer's standing instruction of 2026-12-16: the test hooks gain `projects.raw`, `projects.overwrite` and `projects.create`; a truncated project file is refused as "not a Chromavel design", since without the end of the archive no ZIP is found |
| 2026-12-19 | Approved under the maintainer's standing instruction of 2026-12-16 |
| 2026-12-19 | Created (T-0065): projects stored as `projects/<id>/document.json` in OPFS beside the shared asset store, with an index in IndexedDB; atomic writes by a flushed partial file moved into place; autosave from `DocumentDirty` 1 s after the last change and at most 5 s after the first; a Web Lock per project with take-over and a save sequence against overwriting; the storage banner with "Download a copy"; `.chromavel` files packed and read in the job worker by the engine's code; the home screen, the new-design dialog with a preset catalog, custom sizes and "From image"; recovery from the last autosave; engine notices and the missing-image icon (T-0176, T-0206). OQ-17 resolved by measurement. T-0080 split into T-0231 – T-0238 |
