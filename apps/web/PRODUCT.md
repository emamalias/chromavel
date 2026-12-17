# Product

<!-- impeccable:product-schema 1 -->

The product context for design work on the web application. The product's own documents are the source of truth and are linked, not repeated: [vision](../../docs/product/vision.md), [personas](../../docs/product/user-personas.md), [requirements](../../docs/product/non-functional-requirements.md), [feature inventory](../../docs/product/feature-inventory.md).

## Platform

web

## Users

Maya first: a non-designer making social posts, flyers and presentation graphics quickly, often on a laptop, who wants good-looking results without learning a tool. When her needs conflict with the power user's (Daniel: freelancer who also edits photos), the editor serves Maya by default, and power features stay reachable through menus, shortcuts and panels opened on demand (maintainer, 2026-12-17). Team leads, self-hosting administrators and developers are secondary audiences of the editor UI.

## Product Purpose

An open-source visual design editor in the browser: layouts with artboards, text, shapes and images, with real photo editing in the same document, stored in an open, portable format and self-hostable. Success is a first design made quickly by someone who has never used it, and a power user not having to leave for a second tool.

## Positioning

The approachable design workflow of template-driven tools, with real photo editing, open source, self-hostable, an open file format, and one Rust engine that renders and edits the same document in the browser, on the desktop, on a server and from the command line.

## Operating Context

A desktop or laptop browser (Chromium, Firefox, Safari) at 1,024 × 768 or wider; touch and pen on tablets later. Long sessions on one document: the canvas is the work, and the interface around it should recede. Keyboard shortcuts for frequent actions; screen-reader users operate the document through the layers panel and numeric fields.

## Capabilities and Constraints

- The engine (Rust in a worker) draws the canvas, including selection outlines and handles; the UI never draws document content or computes geometry. Floating controls tied to the selection must take their positions from the engine's view models.
- MVP (v0.1) scope: one artboard, shapes, images, text, layers and properties, alignment, clipboard and shortcuts, local projects, PNG and JPEG export. Templates, the asset library and stock or icon sources need the server (Phase 6) and are not in the MVP.
- Components are built on React Aria Components in `packages/ui` with design tokens; every user-visible string comes from the message catalog; light and dark themes follow the system with an override.
- The header is compact (maintainer, 2026-12-17): document title, a file menu, undo and redo, and share and export; other commands live in menus, shortcuts and later the command palette.
- Undecided: the visual identity (see Brand Commitments).

## Brand Commitments

The name Chromavel. No logo, wordmark or signature color exists yet; the redesign may define a simple wordmark and accent (maintainer, 2026-12-17). Canva's interaction patterns may be followed; its branding, visuals and assets must not be copied (it is a proprietary product).

## Evidence on Hand

No screenshots, testimonials or user research exist; do not invent them. Bundled fonts are in `assets/fonts/`.

## Product Principles

1. The canvas is the work: chrome recedes, and the document gets the space.
2. Approachable first, deep on demand: the first design needs no learning; depth is one step away, never in the way.
3. One source of truth: the engine owns the document, geometry and drawing; the interface shows its view models and sends commands.
4. Everyone can use it: keyboard, screen reader, zoom and reduced motion are first-class from the first release.
5. Open by default: nothing in the interface implies lock-in to a service.

## Accessibility & Inclusion

WCAG 2.2 AA for the application chrome; every command reachable by keyboard with visible focus; the layers panel is the accessible representation of the canvas; reduced motion, high contrast, color scheme and 200% zoom respected; pointer targets at least 24 × 24 CSS px ([NFR-50 – NFR-56](../../docs/product/non-functional-requirements.md#accessibility)).
