# User Journeys

End-to-end flows the product must support. Each journey names the release at which it must work completely and the features it depends on. Journeys J1 and J2 define the MVP end-to-end tests.

| ID | Journey | Persona | Works from |
| --- | --- | --- | --- |
| J1 | [First design from a blank canvas](#j1--first-design-from-a-blank-canvas) | Maya | v0.1 |
| J2 | [Quick photo fix](#j2--quick-photo-fix) | Maya, Daniel | v0.1 |
| J3 | [Return to yesterday's work](#j3--return-to-yesterdays-work) | Everyone | v0.1 |
| J4 | [Design from a template](#j4--design-from-a-template) | Maya | v0.4 |
| J5 | [Professional composite](#j5--professional-composite) | Daniel | v1.0 |
| J6 | [Team review](#j6--team-review) | Priya | v1.x |
| J7 | [Self-hosted installation](#j7--self-hosted-installation) | Sam | v0.4 |
| J8 | [Bulk generation](#j8--bulk-generation) | Alex | v0.1 (CLI), v2.x (API) |

## J1 — First design from a blank canvas

```mermaid
flowchart LR
    A[Open Chromavel] --> B[Choose size preset<br/>or custom dimensions]
    B --> C[Drop a photo<br/>onto the canvas]
    C --> D[Add heading text]
    D --> E[Add a shape<br/>behind the text]
    E --> F[Align and arrange layers]
    F --> G[Export PNG]
```

| Step | Expected behavior | Features |
| --- | --- | --- |
| Open | Editor is interactive without sign-in. Empty state offers "New design" and "Open file". | PL-12 |
| Choose size | Presets (for example square post, story, A4) and custom width and height. | TP-08, ED-01 |
| Drop a photo | Image appears at the drop position, fitted inside the artboard, selected. Large photos show a progress indicator and never block the UI. | AS-01, LY-01 |
| Add text | Text tool or shortcut; typing starts immediately; properties panel shows font, size, color, alignment. | TY-01, TY-05 |
| Add a shape | Drag to draw; reorder below the text in the layers panel or with a shortcut. | VG-01, ED-14 |
| Align | Select both, align centers. Mistakes are undone with the standard shortcut. | ED-09, ED-10 |
| Export | Dialog with format, scale and quality; the file downloads. | IO-01, IO-02, IO-11 |

**Failure cases to handle:** unsupported file type dropped (clear message), image larger than the supported size (offer downscale), browser without GPU support (explain, do not crash).

## J2 — Quick photo fix

1. Create a document from an image ("Open image" sizes the artboard to the photo).
2. Select the image; the properties panel shows the adjustments section.
3. Drag exposure, contrast and temperature sliders; the canvas updates while dragging.
4. Compare with the original by holding a "show original" control; reset single adjustments or all.
5. Export as JPEG with a quality setting.

**Requirements:** adjustments are non-destructive and stored in the document (PH-03 – PH-06, PR-02); slider latency meets [non-functional-requirements.md](non-functional-requirements.md#interaction); one slider drag is one undo step.

## J3 — Return to yesterday's work

1. User closes the tab without saving explicitly.
2. Next day, opens Chromavel; the project list shows the project with a thumbnail and last-modified time.
3. Opens it; the document is exactly as left, including adjustments and text. Undo history is not restored (documented limitation).
4. User saves a `.chromavel` file to disk as a backup and can open it on another machine.

**Requirements:** autosave (PR-13), portable file (PR-10), migrations (PR-11). **Failure cases:** storage quota exceeded (warn before data loss, offer file download), storage cleared by the browser (explain that local storage is not a backup; this is why file export exists).

## J4 — Design from a template

```mermaid
flowchart LR
    A[Browse or search templates] --> B[Preview]
    B --> C[Create project from template]
    C --> D[Replace placeholder image<br/>by dropping a photo on it]
    D --> E[Edit text]
    E --> F[Apply brand colors]
    F --> G[Export or share]
```

**Requirements:** template library with categories and search (TP-01, TP-10), image frames that keep their shape and crop when content is replaced (LY-12), missing-font handling with substitution notice (TY-02), cloud project storage (PL-03).

## J5 — Professional composite

1. Import a PSD from a previous tool; review the import report listing converted and rasterized items.
2. Cut out a subject using selection tools and refine a mask with a brush.
3. Add adjustment layers clipped to the subject; set blend modes.
4. Add vector shapes and typography; align with guides and snapping.
5. Export a print-ready PDF and a web-sized WebP.

**Requirements:** IO-07, IM-01 – IM-08, LY-10, LY-11, PH-14, ED-05, IO-05, IO-03.

## J6 — Team review

```mermaid
sequenceDiagram
    actor Designer
    actor Reviewer as Priya (reviewer)
    participant P as Chromavel
    Designer->>P: Share project with workspace (comment access)
    P-->>Reviewer: Notification with link
    Reviewer->>P: Open, add comment pinned to an element
    P-->>Designer: Comment appears live
    Designer->>P: Edit, resolve comment
    Reviewer->>P: Compare with earlier version, approve
```

**Requirements:** CO-01, CO-04, CO-05, CO-06, CO-07, and for live updates CO-03.

## J7 — Self-hosted installation

1. Read the self-hosting guide; copy the example Compose file and environment template.
2. Set domain, database, object storage and identity provider settings.
3. Start; the first registered user becomes instance administrator.
4. Configure quotas and disable outbound integrations in the admin dashboard.
5. Run the documented backup; later upgrade by changing the image tag; migrations run automatically.

**Requirements:** PL-10, PL-11, PL-07, PR-20, PR-24. **Failure cases:** misconfiguration reported at startup with a precise message; failed migration leaves the previous version runnable.

## J8 — Bulk generation

1. Designer prepares a template with named layers (for example `title`, `price`, `product-image`).
2. Developer runs the CLI with the template file and a data file mapping layer names to values.
3. The engine produces one exported image per data row.
4. Later, the same operation is available through the HTTP automation API.

**Requirements:** PL-15, IO-13, stable node names and IDs, deterministic rendering between browser and native builds (PR-06).

## Journey coverage of the MVP

| Journey | MVP coverage |
| --- | --- |
| J1 | Complete |
| J2 | Complete, without crop |
| J3 | Complete |
| J8 | Rendering and export of an existing file through the CLI; data-driven substitution arrives with M12.5 |
| J4 – J7 | Not in the MVP |
