# User Personas

Personas guide prioritization. When a feature decision is unclear, ask which persona it serves and at which release that persona becomes a target.

| Persona | Primary from | Summary |
| --- | --- | --- |
| [Maya](#maya--the-content-maker) | v0.1 | Makes social and marketing content, not a designer |
| [Daniel](#daniel--the-power-user) | v0.2 | Freelance designer who wants depth |
| [Priya](#priya--the-team-lead) | v0.4 | Runs a marketing team, needs consistency |
| [Sam](#sam--the-self-hosting-administrator) | v0.4 | Operates Chromavel for an organization |
| [Alex](#alex--the-developer) | v0.1 (CLI), Phase 12 (plugins) | Automates and extends |

## Maya — the content maker

- **Role:** owner of a small bakery; handles the shop's social media herself.
- **Skill:** comfortable with web apps; no design training; has used Canva.
- **Goals:** make a good-looking post or flyer in minutes; reuse a look across posts; fix a dull phone photo.
- **Frustrations:** paywalled features, needing an account for everything, tools with hundreds of unexplained buttons.
- **Needs from Chromavel:** size presets, templates, drag and drop, obvious text and image controls, one-click export, sensible defaults.
- **Devices:** laptop, sometimes a tablet.
- **Success:** exports her first design in under five minutes without reading documentation.
- **Key features:** ED-01, ED-08, TY-01, PH-03 – PH-06, IO-01, TP-01, TP-02, AI-01.

## Daniel — the power user

- **Role:** freelance graphic designer; uses Photoshop or Affinity daily.
- **Skill:** expert; shortcut-driven; cares about precision and non-destructive workflows.
- **Goals:** do client work in one tool; hand editable files to clients who do not own professional software; keep ownership of his files.
- **Frustrations:** subscription lock-in; web tools that feel imprecise or slow; destructive edits.
- **Needs from Chromavel:** adjustment layers, masks, blend modes, curves, pen tool, typographic control, precise numeric input, guides and snapping, PSD and SVG import, keyboard access to everything.
- **Devices:** desktop with a large display, sometimes a pen tablet.
- **Success:** completes a real client job without opening another editor.
- **Key features:** LY-10, LY-11, PH-14, PH-15, VG-04, VG-06, ED-05, IO-05, IO-07, IM-01 – IM-08.

## Priya — the team lead

- **Role:** marketing lead at a 40-person company.
- **Skill:** intermediate; reviews more than she designs.
- **Goals:** keep everything on brand; let non-designers produce material safely from approved templates; review and approve quickly.
- **Frustrations:** off-brand material, files scattered across drives, unclear versions.
- **Needs from Chromavel:** team workspace, shared templates and brand assets, roles and permissions, comments, version history, sharing links.
- **Devices:** laptop.
- **Success:** a colleague creates an on-brand post from a locked template without asking for help.
- **Key features:** CO-01 – CO-07, TP-09, AS-04, PL-04, PL-05.

## Sam — the self-hosting administrator

- **Role:** IT administrator at a school district (alternatively: an agency with confidentiality obligations).
- **Skill:** strong in operations (containers, reverse proxies, single sign-on); not a designer.
- **Goals:** provide a design tool that keeps data on the organization's infrastructure; integrate with existing identity; predictable upgrades and backups.
- **Frustrations:** software that phones home, undocumented configuration, upgrades that break data.
- **Needs from Chromavel:** container deployment, clear configuration reference, OpenID Connect, storage quotas, backup and restore, ability to disable all external requests, admin dashboard.
- **Success:** installs from documentation in under thirty minutes and upgrades without data loss.
- **Key features:** PL-02, PL-07, PL-08, PL-10, PL-11, PR-24 in [product-requirements.md](product-requirements.md).

## Alex — the developer

- **Role:** developer at an e-commerce company; also a likely open-source contributor.
- **Skill:** expert programmer; comfortable with Rust or TypeScript.
- **Goals:** generate thousands of product banners from a template and a data feed; build a plugin connecting Chromavel to the company's asset system; possibly contribute to the engine.
- **Frustrations:** design tools without APIs, undocumented formats, brittle browser automation.
- **Needs from Chromavel:** documented file format, CLI and HTTP rendering API, plugin API, clear architecture and contribution documentation.
- **Success:** renders a modified template headlessly on the first afternoon.
- **Key features:** PL-13, PL-15, IO-13, PR-15, PR-33.

## Secondary audiences

| Audience | Relevance | Notes |
| --- | --- | --- |
| Students and educators | High after v0.4 | Free, self-hostable, no accounts required locally |
| Non-profits | High | Same reasons as Sam and Maya combined |
| Illustrators and digital painters | Low | Better served by Krita |
| UI and UX designers | Low | Better served by Figma or Penpot |
| Print professionals | Low before color management | See [OQ-09](../architecture/open-questions.md#oq-09-color-management-beyond-srgb) |

## Accessibility considerations across personas

Any persona may rely on a keyboard, a screen reader for the application chrome, high contrast, reduced motion or enlarged UI. Requirements are in [non-functional-requirements.md](non-functional-requirements.md#accessibility).
