# Phase 11 — Animation and Video

**Goal:** designs can move: animated properties, a timeline, animated exports and video layers.

**Release:** v2.x · **Status:** see [milestones.md](milestones.md#phase-11--animation-and-video)

**Architecture to read first:** [rendering-engine.md](../architecture/rendering-engine.md#planned-evolution), [data-model.md](../architecture/data-model.md).

**Phase exit:** an animated social post with entrance animations, an animated headline and a trimmed video clip plays in the editor in real time and exports to video and GIF.

**Planning note:** this phase is the furthest out and the most likely to change. Milestones are outlines. M11.1 must produce the detailed design; re-plan the phase afterwards. The main architectural requirement on earlier phases is already in place: the renderer draws a document *state*, so an animated document only needs "document at time t" evaluated before scene build.

**Constraints known today:**

- Video decoding and encoding in browsers go through WebCodecs; availability and codec support vary by browser and must be surveyed when the phase starts.
- Patent-encumbered codecs are used only through platform encoders ([competitive-analysis.md](../product/competitive-analysis.md#licensing-restrictions)).
- Native and server builds need a separate decoding and encoding path, with its own licensing review.
- Audio is out of scope unless video export requires pass-through of a clip's own audio; this is decided in M11.1.

---

## M11.1 — Animation model and evaluation

- **Objective:** documents can describe change over time, and the engine can evaluate any moment.
- **Scope:** per-artboard timeline with duration and frame rate; animatable properties (transform, opacity, paint colors, effect and adjustment parameters, text reveal progress); keyframes with easing; evaluation of a document snapshot at time `t`; playback clock in the session; cache strategy for animated content; file-format extension with migration; decision on audio.
- **Features:** foundation for AV-01 – AV-09.
- **Technical considerations:** write SPEC-ANI-001 first; animation data is additive to static properties (the static value is the default when no track exists); evaluation must not mutate the document or create history entries; caches keyed so transform and opacity animation reuse content textures; interaction with collaboration ops.
- **Dependencies:** M8.9.
- **Deliverables:** animation model; evaluator; playback in the engine; format migration; re-planned phase file.
- **Testing:** evaluator unit tests for interpolation and easing; determinism (frame `n` renders identically regardless of playback history); golden frames.
- **Performance:** transform and opacity animation of the reference document plays at 60 fps.
- **Acceptance criteria:**
  - [ ] Any frame can be rendered directly without playing from the start.
  - [ ] Documents without animation are unaffected in behavior, performance and file content.
  - [ ] Files from earlier versions open unchanged.
- **Complexity:** Very Large — design spike first, then split.

## M11.2 — Timeline and keyframes

- **Objective:** users can create and edit animation directly.
- **Scope:** timeline panel with layers as rows, playhead, scrubbing, zoom; add, move, copy and delete keyframes; easing editor; auto-keyframe mode; playback controls and loop; per-layer in and out times.
- **Features:** AV-01, AV-02.
- **Technical considerations:** write SPEC-ANI-002 first; the timeline must be keyboard-operable and expose a non-visual list of keyframes; scrubbing uses the same evaluation path as playback.
- **Dependencies:** M11.1.
- **Deliverables:** timeline feature; keyframe commands.
- **Testing:** component and end-to-end tests; accessibility checks; undo for every keyframe operation.
- **Performance:** scrubbing at 60 fps on the reference document.
- **Acceptance criteria:**
  - [ ] Every keyframe operation is undoable and keyboard-accessible.
  - [ ] Editing a property with auto-keyframe on creates or updates a keyframe at the playhead.
- **Complexity:** Large

## M11.3 — Animation presets and transitions

- **Objective:** motion without manual keyframing.
- **Scope:** entrance, emphasis and exit presets (fade, slide, scale, rotate, and similar); text animations by character, word or line; transitions between consecutive artboards used as scenes or slides; preset parameters (duration, delay, direction, easing).
- **Features:** AV-03, AV-04, AV-05.
- **Technical considerations:** write SPEC-ANI-003 first; presets expand into ordinary tracks or are stored as parametric presets evaluated at playback (decide in the specification; parametric presets stay editable); honor reduced-motion preference in previews and offer static export.
- **Dependencies:** M11.2.
- **Deliverables:** preset library; text animation support; scene transitions.
- **Testing:** golden frames for each preset at fixed times.
- **Performance:** per-character animation of 200 glyphs at 60 fps.
- **Acceptance criteria:**
  - [ ] Applying a preset is one undo step and remains adjustable.
  - [ ] Presets distributed in extension packs load through the same mechanism.
- **Complexity:** Medium

## M11.4 — Animated export

- **Objective:** export motion as GIF and video.
- **Scope:** frame-accurate offline rendering of the timeline; animated GIF and animated WebP or PNG; video export through WebCodecs in the browser with open codecs preferred and platform codecs where available; container muxing; server-side export for long renders; resolution and frame-rate options; progress and cancellation.
- **Features:** AV-06, AV-09.
- **Technical considerations:** write SPEC-ANI-004 first; survey codec support per browser and define fallbacks; export renders each frame at exact time, independent of real-time playback; memory-bounded streaming to the encoder; native path and licensing reviewed separately.
- **Dependencies:** M11.1.
- **Deliverables:** exporters registered in the export framework from M7.1; codec support matrix in [known-limitations.md](../tasks/known-limitations.md).
- **Testing:** decode exported files and compare sampled frames with golden frames; duration and frame-count checks; cancellation.
- **Performance:** export faster than real time for 1080p transform animations on the reference laptop where hardware encoding is available.
- **Acceptance criteria:**
  - [ ] Exported frames match the editor at the same timestamps within tolerance.
  - [ ] Unsupported codec choices are not offered on the current device.
- **Complexity:** Large

## M11.5 — Video layers

- **Objective:** video clips as layers in a design.
- **Scope:** import video files as assets; video node kind with poster frame; trim in and out; playback synchronized with the timeline; adjustments and masks applied to video frames through the existing pipeline; export including video layers.
- **Features:** AV-07, AV-08.
- **Technical considerations:** write SPEC-ANI-005 first; frame-accurate seeking and decode-ahead buffering through WebCodecs; video assets are large, so storage, upload and quotas need review; frames flow as GPU textures without CPU copies where the platform allows; audio handling per the M11.1 decision.
- **Dependencies:** M11.2, M11.4.
- **Deliverables:** video asset support; node kind; playback and export integration.
- **Testing:** seek accuracy tests; synchronization tests; export frame comparison.
- **Performance:** 1080p clip playback with one adjustment at 30 fps or better on the reference laptop.
- **Acceptance criteria:**
  - [ ] Scrubbing shows the correct video frame for each timeline position.
  - [ ] Trim points are respected exactly in export.
  - [ ] Projects with video remain openable (with poster frames) on devices that cannot decode the clip.
- **Complexity:** Very Large — split after the M11.1 design.
