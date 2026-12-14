# Phase 10 — AI Features

**Goal:** AI-assisted editing that is optional, provider-independent and non-destructive.

**Release:** v1.x · **Status:** see [milestones.md](milestones.md#phase-10--ai-features)

**Architecture to read first:** [SPEC-AI-001](../specifications/ai/provider-abstraction.md), [security.md](../architecture/security.md#outbound-requests), [plugin-architecture.md](../architecture/plugin-architecture.md).

**Phase exit:** background removal works locally in the browser with no server and no provider key; generative features work with at least two different configured providers; with AI disabled the product has no missing or broken UI.

**Principles for every AI feature:**

1. **Optional.** The product is complete without it; instances can disable AI entirely.
2. **Provider-independent.** Features target capabilities (for example "segment subject"), not vendors.
3. **Non-destructive.** Results arrive as new nodes, masks or assets; the original is kept; everything is undoable.
4. **Transparent.** The UI states whether processing is local or which provider receives the data, before sending.
5. **No secrets in the client.** Provider keys live on the server or, for local-only setups, in the user's own configuration.
6. **Honest about variability.** Generated results are not deterministic and are excluded from golden tests; plumbing is tested with a deterministic fake provider.

**Planning note:** model capabilities and provider offerings change quickly. Re-plan this phase when it becomes next; the abstraction in M10.1 is the stable part.

---

## M10.1 — Provider abstraction and task plumbing

- **Objective:** a common path for all AI tasks, local and remote.
- **Scope:** capability catalog (segment, upscale, inpaint, generate image, edit image, generate text, suggest layout); `AiProvider` interface for server-side providers and for local in-browser models; task lifecycle (submit, progress, cancel, result) over the job system; settings for provider configuration per instance and per workspace with encrypted keys; usage metering against quotas; consent and disclosure UI; deterministic fake provider for tests.
- **Features:** foundation for AI-01 – AI-09; PR-32.
- **Technical considerations:** finalize SPEC-AI-001; inputs and outputs are assets and structured parameters; results are applied through normal commands with `Origin` recording the task; outbound controls from the security document; local models loaded on demand and cached.
- **Dependencies:** M6.5.
- **Deliverables:** provider interface; task endpoints; local model runner in a worker; settings UI; fake provider.
- **Testing:** lifecycle tests with the fake provider including failure, timeout and cancellation; quota enforcement; no-outbound mode test.
- **Performance:** task overhead excluding inference under 300 ms.
- **Acceptance criteria:**
  - [ ] A feature can switch providers by configuration only.
  - [ ] With no provider configured, AI entry points are hidden or explain how to enable them.
  - [ ] No provider key is ever sent to a browser.
- **Complexity:** Medium

## M10.2 — Background removal

- **Objective:** one-click subject cut-out.
- **Scope:** segmentation of an image node producing a raster mask on that node (non-destructive, refinable with mask tools from M8.5 when available); local in-browser model as the default path; optional remote provider for higher quality; edge refinement options.
- **Features:** AI-01, PH-11.
- **Technical considerations:** write SPEC-AI-002 first; resolve [OQ-20](../architecture/open-questions.md#oq-20-local-ai-model-licensing) by selecting a permissively licensed model; model size and download handled with progress and caching; inference in a dedicated worker with GPU acceleration where available and a slower fallback.
- **Dependencies:** M10.1, M5.10 (masks). Refinement by painting needs M8.5.
- **Deliverables:** local model integration; command and UI; model license record.
- **Testing:** quality evaluated on a fixed image set with a numerical overlap metric and a minimum threshold; plumbing tests with the fake provider; offline test.
- **Performance:** local result for a 12 MP image within 5 s on the reference laptop after the model is loaded; UI never blocked.
- **Acceptance criteria:**
  - [ ] Works with the network disconnected once the model is cached.
  - [ ] The result is an editable mask; removing it restores the original image.
  - [ ] The shipped model's license permits commercial use and redistribution.
- **Complexity:** Large

## M10.3 — Upscaling and enhancement

- **Objective:** increase resolution and improve quality of photos.
- **Scope:** upscale 2× and 4× producing a new asset linked to the node, with the original retained and switchable; AI denoise and auto-enhance as alternatives to the classical tools in Phase 4.
- **Features:** AI-03, PH-13 (AI variant).
- **Technical considerations:** write SPEC-AI-003 first; tiled inference for large images; result dimensions respect import limits; local model where feasible, provider otherwise.
- **Dependencies:** M10.1.
- **Deliverables:** commands and UI; model or provider integrations.
- **Testing:** plumbing tests; tile seam checks on results; quality spot-check set.
- **Performance:** progress reporting at least every second; cancellable.
- **Acceptance criteria:**
  - [ ] The original asset remains available and the change is undoable.
  - [ ] No visible tile seams in results on the check set.
- **Complexity:** Medium

## M10.4 — Generative imaging

- **Objective:** create and modify imagery from text.
- **Scope:** text-to-image inserting a new image node; generative fill and object removal using a pixel selection as the inpainting region, with results as a new raster layer above the original; instruction-based image editing; multiple variations to choose from; prompt history per project.
- **Features:** AI-02, AI-04, AI-05, AI-07.
- **Technical considerations:** write SPEC-AI-004 first; provider terms and content policies surfaced to operators; results stored as ordinary assets with generation metadata (provider, model, prompt) kept in the document's extension data for provenance; consider content credentials as a follow-up.
- **Dependencies:** M10.1, M8.3.
- **Deliverables:** commands and UI; at least two provider integrations to prove independence.
- **Testing:** plumbing with the fake provider; provider contract tests against recorded responses; error and moderation-rejection handling.
- **Performance:** provider-bound; the UI shows progress and remains fully usable.
- **Acceptance criteria:**
  - [ ] The same feature works with two different providers by configuration.
  - [ ] Generated content arrives as new layers; originals are untouched.
  - [ ] Provenance metadata is recorded and survives save and reload.
- **Complexity:** Large

## M10.5 — Text and layout intelligence

- **Objective:** assistance with copy and composition.
- **Scope:** text generation and rewriting inside text nodes (shorten, change tone, translate); layout suggestions for the current artboard as previewable alternatives; text-to-design producing an editable draft by selecting and filling a template rather than generating pixels; alt-text suggestions for exported images.
- **Features:** AI-06, AI-08, AI-09.
- **Technical considerations:** write SPEC-AI-005 first; layout and text-to-design operate on a compact structured description of the document and return **commands or ops**, validated by the engine like any plugin transaction; depends on the quality of the template library and may need layout constraints ([OQ-24](../architecture/open-questions.md#oq-24-layout-constraints-for-resize)); highly exploratory, so begin with a spike and narrow the scope.
- **Dependencies:** M10.1, M6.6.
- **Deliverables:** spike report; text assistance; whichever layout features the spike supports.
- **Testing:** validation that model output can never produce an invalid document; plumbing tests with the fake provider.
- **Performance:** suggestions arrive asynchronously and never block editing.
- **Acceptance criteria:**
  - [ ] All AI-produced document changes pass engine validation and are single undo steps.
  - [ ] Text assistance works on a selection range and preserves formatting.
  - [ ] Scope decisions from the spike are recorded.
- **Complexity:** Very Large — spike first, then split.
