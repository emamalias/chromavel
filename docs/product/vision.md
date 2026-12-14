# Product Vision

## Vision statement

Chromavel is an open-source visual design platform where anyone can make graphics, edit photos and produce content, and where advanced users are not forced to leave for a second tool. It runs in the browser, can be self-hosted, and stores work in an open, portable format.

## The problem

- **Template-driven design tools** (Canva) are easy but closed, cloud-only and shallow for photo work. Users cannot self-host, cannot keep their files outside the service, and cannot extend the product.
- **Professional editors** (Photoshop, Affinity, GIMP, Krita) are deep but intimidating, desktop-bound or built on legacy architectures that are hard to bring to the web.
- **Open-source options** split along the same line: strong raster editors, strong vector editors, but no approachable, web-native, all-in-one design tool with a modern engine.

People who make marketing material, social content or presentations routinely need both: a quick layout with text and shapes, and a real fix for the photo inside it.

## What Chromavel is

1. **A design editor** for layouts: artboards, text, shapes, images, templates.
2. **A photo editor** inside the same document: non-destructive adjustments, filters, masks, and later pixel-level tools.
3. **A reusable engine**: a Rust library that renders and edits documents in the browser, on the desktop, on a server and from the command line.
4. **A platform**: optional accounts, cloud projects, teams, templates and plugins, available hosted or self-hosted.

## What Chromavel is not

- Not a Photoshop clone. Pixel-perfect PSD compatibility and the full professional retouching toolset are not goals.
- Not a UI design tool. Components, auto-layout, prototyping and developer handoff (Figma's core) are out of scope.
- Not a digital painting application. Krita-level brush engines are out of scope.
- Not a stock content company. Chromavel integrates third-party content sources; it does not aim to own a content library.

## Target users

Described in detail in [user-personas.md](user-personas.md). In short: non-designers who need good-looking content quickly, freelancers and power users who want one tool, teams that need brand consistency, organizations that must self-host, and developers who automate or extend design workflows.

## Positioning

| | Canva | Photopea | GIMP / Krita | **Chromavel** |
| --- | --- | --- | --- | --- |
| Approachable design workflow | Yes | No | No | Yes |
| Real photo editing | Limited | Yes | Yes | Yes (grows over time) |
| Runs in the browser | Yes | Yes | No | Yes |
| Open source | No | No | Yes | Yes |
| Self-hostable | No | Limited | n/a | Yes |
| Open, documented file format | No | Uses PSD | Yes | Yes |
| Engine usable headless | No | No | Partially | Yes |

The full analysis is in [competitive-analysis.md](competitive-analysis.md).

## Differentiators

1. **One document, two depths.** Layout simplicity by default, with non-destructive photo editing on any image without switching applications.
2. **Open and portable.** A documented `.chromavel` container that can be backed up, versioned, inspected and converted. No lock-in.
3. **Local-first.** The editor works without an account or a server. Cloud features are additive.
4. **Self-hosting as a first-class deployment**, not an afterthought.
5. **An engine, not just an app.** The same Rust core powers the browser, the CLI and server-side rendering, which enables automation such as generating many designs from one template and a data source.
6. **Keyboard-first and accessible.** Every action reachable from the keyboard and a command palette.
7. **Provider-independent AI.** AI features work with local models or any configured provider, and the product stays fully usable without them.
8. **Extensible.** Tools, effects, importers and exporters are plugins from the first internal version of the engine.

## Product principles

1. **Non-destructive by default.** Edits are parameters, not baked pixels, unless the user chooses a pixel tool.
2. **Fast feedback.** Interaction stays at display frame rate; slow work happens in the background with a preview.
3. **Progressive disclosure.** Simple surface, advanced controls one step away, never in the way.
4. **Your files are yours.** Export, backup and migration always work.
5. **Honest scope.** A smaller feature that works well beats a larger one that is unreliable.
6. **Consistency over novelty.** Follow established conventions for shortcuts and tool behavior unless there is a clear reason not to.

## Long-term direction

| Horizon | Outcome |
| --- | --- |
| MVP (v0.1) | A local-first editor proving the Rust engine and editor architecture: images, text, shapes, layers, basic adjustments, PNG and JPEG export |
| v0.2 – v0.5 | Full photo adjustments, vector and typography, cloud platform with templates and assets, broad import and export |
| v1.0 | Pixel-level editing, stable file format, production-ready hosted and self-hosted deployments |
| After 1.0 | Real-time collaboration, AI features, animation and video, desktop application, public plugin ecosystem |

Details and ordering: [roadmap/overview.md](../roadmap/overview.md).

## Success measures

| Measure | Target |
| --- | --- |
| A new user creates and exports a simple design without help | Under 5 minutes |
| Interaction frame rate on a typical document | 60 fps on mid-range hardware, see [non-functional-requirements.md](non-functional-requirements.md) |
| A project saved in any released version opens in every later version | Always |
| Self-hosted installation from documentation | Under 30 minutes |
| A third party renders a document with the engine without the web app | Possible from the MVP onward through the CLI |
