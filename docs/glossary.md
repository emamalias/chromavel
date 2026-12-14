# Glossary

Shared vocabulary. Use these terms exactly in code, specifications and UI discussions.

| Term | Meaning |
| --- | --- |
| **Adjustment** | A parameterized, non-destructive color or tone operation (for example exposure) applied to an image node or by an adjustment layer. |
| **Adjustment layer** | A node that applies adjustments to everything below it inside its parent. |
| **Artboard** | A top-level node with a fixed size and background that defines an exportable design surface. A slide or a social post is one artboard. |
| **Asset** | An immutable binary (image, font, SVG source) referenced by documents through its content hash. |
| **Bridge** | The message protocol between the UI thread and the engine worker. |
| **Command** | A user intent sent to the engine, such as "align selection left". The engine turns it into a transaction. |
| **Compositor** | The GPU stage that blends cached node content into the final image. |
| **Content cache** | GPU textures holding the rendered content of individual nodes, reused across frames. |
| **Document** | The complete editable state of one project: pages, nodes, asset references and metadata. |
| **Engine** | The Rust core: document model, history, tools, rendering and image processing. Independent of any UI framework. |
| **Host** | Whatever embeds the engine: the browser worker, the desktop shell, the CLI or the server. Provides platform services through the `Host` trait. |
| **Interaction** | A gesture in progress (for example a drag) that previews changes and commits a single transaction when it ends. |
| **Layer** | User-facing word for a node in the layers panel. In code the term is always *node*. |
| **Node** | An element of the document tree: artboard, group, shape, image, text, path, raster or adjustment layer. |
| **Op** | The smallest reversible mutation of a document. Only ops change the document. |
| **Overlay** | Editor chrome drawn on the canvas by the engine: selection outlines, handles, guides. Never exported. |
| **Page** | An infinite canvas inside a document that holds artboards and loose nodes. |
| **Pasteboard** | The area of a page outside any artboard. |
| **Project** | A document plus its assets and metadata, stored as a `.chromavel` file or as a server record. |
| **Proxy** | A reduced-resolution version of an image used for interactive previews. |
| **Raster layer** | A node that owns editable pixels, stored as tiles. Target of brushes and other destructive tools. |
| **Session** | A running engine instance editing one document. |
| **Tool** | An engine state machine that interprets input events (select, shape, text, pen, brush). |
| **Transaction** | An ordered group of ops applied atomically and undone as one step. |
| **View model** | Read-only summaries of engine state (layer tree, selection properties, history) pushed to the UI. |
| **Viewport** | The mapping between page coordinates and screen pixels (zoom and pan). Not part of the document. |
| **Workspace** | A server-side container for projects, assets and members: personal or belonging to an organization. |
