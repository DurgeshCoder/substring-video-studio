# AI Video Studio — Product Requirements Document

**Version:** 2.0 — **FINAL for Build 1** (supersedes 1.x drafts)  
**Date:** 12 December 2026  
**Product:** Local-first AI video editor for educators  
**Product name:** AI Video Studio (renamed from AI Video Studio, earlier LCWD Studio, Dec 2026)  
**Primary platform:** Desktop (Tauri + React + Rust); first target macOS on Apple Silicon (see §16.1)
**Companion documents:** ARCHITECTURE.md v2.0, UI_DESIGN.md v1.0, DATABASE_DESIGN.md, PROJECT_PLAN.md (Build 1), AGENTS.md

**Status:** Requirements are frozen for Build 1 (§0). Changes after this point go through a new PRD version with a changelog entry. Items marked "creator to confirm" have a working default, so they do not block the build.

## 0. Build 1 scope (frozen)

Build 1 is the first usable desktop app the creator installs and tests on real lectures. It must work end to end on the three provided parts (12.1, 12.2, 12.3). It is not a mock: everything listed here works, and anything not listed is visibly disabled.

| In Build 1 (working) | Not in Build 1 (visible but disabled, or absent) |
|---|---|
| Home screen, create/open/save/autosave projects | Qualified Auto mode (needs §18 gates) |
| Import MP4/MOV/MKV parts; probe; numeric ordering with confirmation | Mid-lecture silence removal (P2) |
| Edge analysis: floor-relative loudness onset/offset with padding; edge screen-activity warning; trim suggestions in the Review tab; approve/reject/adjust | VAD (Silero), whisper transcription, retakes, AI providers |
| Joined timeline: V1 parts, A1 waveform, overlay tracks T/I; trims, joins, split, ripple delete, undo/redo | Shapes/arrows, captions, loudness normalization, intro/outro clips |
| Lecture fade-in/out; join transitions (crossfade default 0.4 s, dip, cut) | Batch folder processing |
| Overlay library with drag-and-drop text and image overlays; inspector styling; In/Out animations (fade, slide, scale) | OCR, layout auto-detection (manual webcam region only) |
| Program/source preview with overlay handles | Cloud anything |
| Export dialog with settings (resolution, FPS, quality, hardware/software encoder, audio bitrate, range, destination, cut report); progress, cancel, validation | Signed installer (Build 1 runs as a dev/unsigned build) |
| Settings screen (general, editing defaults, auto-trim, export defaults, tools, storage, shortcuts) | |

Build 1 acceptance (the creator's test): import 12.1–12.3 → order confirmed → trims suggested and approved → joined lecture previews with fade-in, two subtle crossfades and fade-out → place one text overlay with animation → export 1080p MP4 → the exported file plays, has no clipped first/last words, no clicks at joins, A/V sync within 50 ms, and sources are unchanged.

**Changes in 2.0:** Frozen Build 1 scope (§0). Part 3 evidence, including silent typing that whole-frame difference misses (§16.1). New requirements: export settings (FR-26), settings screen (FR-27), overlay animations (FR-28). Professional editor UI specified in UI_DESIGN.md (§12). Open questions closed with defaults (§16.1).

**Changes in 1.2:** Added the measured profile of the first real lecture sample (§16.1). The fixed -35 dBFS silence default is replaced by a threshold relative to each file's noise floor (§6). Webcam masking now follows overlay position changes (§6, §18.2). Silent whiteboard drawing and canvas pan/zoom are protected like silent coding (§6, §15, §18.2). OBS recording assumptions and OBS chapter markers as optional retake evidence are recorded (§3, §18.2). macOS on Apple Silicon is the first target (§13).

**Changes in 1.3:**
- New P0 feature: trim the silent start and end of every recorded part, then join the trimmed parts in order (§6.1, FR-20, FR-21).
- Lecture parts are ordered by numeric file-name sorting, with confirmation (FR-21).
- Course presets (FR-22).
- Each automatic edit is individually reversible (FR-23).
- Dead-air, edge-silence and retake potential are measured on raw recordings before M3 (FR-24, §16).
- Storage for ground-truth labels and timed manual baselines (§18.5).
- Start/end trim is its own action class, with a separate gate (§18.1, §18.3).

**Changes in 1.4 (creator decision, 12 Dec 2026):**
- The creator stops recording during long silences and starts a new part, so silence inside a part is intentional teaching time. **The core product is: trim the silent start/end of every part → join in order → add fades → export** (§1, §6.1).
- Mid-lecture silence removal is no longer required. It moves from P0 to P2 (optional, off by default) (§4, §6, §14).
- Fades move from P1 to P0: fade-in at the lecture start, fade-out at the lecture end, with an optional lecture title card and optional transitions between parts (FR-25, §6.2).
- The MVP definition, roadmap, hands-off gate and time-saving metrics are re-scoped to the core workflow (§14, §17, §18.1).

**Changes in 1.5 (creator decisions, 12 Dec 2026):**
- Joins between parts get a light, normal fade: a short, subtle crossfade by default, never flashy or long (§6.2).
- The app never adds a title card automatically. Instead, the UI provides an overlay library (title/text templates, images, diagrams) that the creator drags and drops onto the timeline when needed (FR-09, FR-10, FR-25, §12).
- Part 2 evidence added to §16.1.

## 1. Product vision

Record. Let AI edit. Review. Publish.

**Core workflow (creator-confirmed, v1.4):** record a lecture as several OBS parts → the app trims the silent start and end of every part → joins the parts in order → adds a fade-in at the start (and a fade-out at the end) → exports a finished MP4. The creator already stops recording during long silences, so the app does not need to remove silence inside a part. Everything else (overlays, mid-lecture silence, retakes, AI) is secondary to making this workflow reliable and hands-off.

AI Video Studio reduces repetitive post-production for prerecorded programming courses while preserving the teaching content. It combines a lightweight non-destructive video editor with local analysis and optional AI-assisted editing. The initial customer is the course creator recording approximately one-hour lectures, often in multiple clips, with spoken explanations, screen demonstrations and silent typing. Longer recordings of up to three hours are a proposed validation target, not a proven capability.

## 2. Problem and objectives

Manual review of lengthy lectures, joining takes, trimming dead air and inserting occasional text or diagrams consumes creator time. Audio-only silence removal can destroy useful coding demonstrations. The product must reduce that work without sacrificing content, quality or control.

Proposed success targets (validate on real recordings):

- Reduce active editing time by at least 80% against the creator's manual baseline on a representative set of 10 lectures.
- Preserve every marked protected coding segment in acceptance fixtures; zero unapproved destructive changes.
- Export a 60-minute 1080p lecture with synchronized audio and video, without loading the entire recording into RAM.
- Basic editing and local analysis work offline after dependencies/models are available.
- No mandatory per-video AI API charge; optional cloud costs are visible before use.

## 3. Users and workflow

Primary persona: programming educator producing Hindi, English or Hinglish prerecorded courses. The creator records with OBS. Teaching happens in an IDE/terminal or on a digital whiteboard such as Excalidraw, with a webcam overlay composited into the frame. Lectures arrive as numbered parts (e.g. "12.1 …") to be joined. Recording practice: when a long silent stretch would occur (e.g. waiting for something), the creator stops recording and starts a new part afterwards, so silence that remains inside a part is intentional. Secondary persona: video editor assisting an educator. Broader commercial distribution is a future opportunity, not an MVP commitment.

Typical workflow:

1. Create a project (optionally from a course preset); import the lecture's raw parts. The app orders them by numeric file name (12.1, 12.2, … 12.10) and asks for confirmation when ordering is ambiguous.
2. The app detects the silent start (before the creator first speaks) and silent end (after the creator last speaks) of every part, proposes trims, and joins the trimmed parts into a rough cut. The creator previews and adjusts the trims and joins.
3. Run local analysis for silence and screen activity; inspect proposed cuts and protected regions.
4. Optionally transcribe and request AI suggestions for retakes, repeated statements or visual aids.
5. Approve, reject or adjust individual suggestions; add text, diagrams or images manually.
6. Preview the edited sequence; export MP4 and optionally captions.
7. Save project; reopen later without changing original files.

## 4. Scope and release priorities

| Capability | Priority / release |
|---|---|
| Project create/open/save, media import/reorder, preview | P0 / MVP |
| Manual trim, split, remove, ripple join, undo/redo | P0 / MVP |
| Start/end silence trim of every part + ordered auto-join | P0 / MVP (Safe Review first; qualified auto later) |
| Course presets (teaching audio track, layout, thresholds, intro/outro, export) | P0 (basic) / P1 (intro/outro media) |
| Text and image overlays, positioning, duration, preview | P0 / MVP |
| Edge analysis (speech onset/offset, edge screen activity) and approval queue for start/end trims | P0 / MVP |
| Fade-in at lecture start, fade-out at lecture end | P0 / MVP |
| Subtle fade transition at every join between parts | P0 / MVP |
| Professional editor UI, export settings dialog, settings screen, overlay In/Out animations | P0 / Build 1 (UI_DESIGN.md) |
| Overlay library with drag-and-drop (title/text templates, images, diagrams); never auto-inserted | P0 / MVP (with M2 overlays) |
| Mid-lecture silence and visual activity detection with cut suggestions | P2 / optional, off by default (creator splits parts instead) |
| MP4 export, progress, cancellation, errors | P0 / MVP |
| Audio normalization, intro/outro presets | P1 / next release |
| Local multilingual transcription, transcript editing | P1 / next release |
| AI retake/repetition suggestions, optional API integration | P1 / next release |
| Shapes, arrows, captions, overlay fades, coding speed-up | P1 / next release |
| AI diagrams, batch processing, natural language agent | P2 / later |
| Cloud collaboration, marketplace, advanced compositing, multicam | Out of scope initially |

P0 means required for the first useful release, not all implemented at once.

## 5. Functional requirements

| ID | Requirement | Acceptance criteria |
|---|---|---|
| FR-01 | Create, name, save, reopen projects; autosave | Reopen reproduces timeline and settings; crash recovery restores last committed edit |
| FR-02 | Import MP4/MOV/MKV (including OBS Hybrid MP4); probe duration, streams, resolution, FPS, keyframe interval, all audio tracks and chapters; drag reorder | Valid supported fixtures import; unsupported codec or missing audio reports useful error; multi-track audio is listed for teaching-track selection; MKV gets a remuxed preview proxy; sources untouched |
| FR-03 | Preview, play/pause, seek, frame stepping where supported, timeline zoom | Seeking a 60-minute asset works; proxy fallback when platform player cannot decode source |
| FR-04 | Split, trim, remove, reorder and ripple join | Edited duration matches retained segments within one output frame for CFR fixtures |
| FR-05 | Undo/redo; protect selected ranges | Undo restores edits and overlay timing; protected ranges cannot be removed by automatic suggestions |
| FR-06 | Detect quiet intervals with configurable threshold, duration and padding (MVP: used for start/end trim; mid-lecture use is P2 optional) | Synthetic audio fixture returns expected intervals within analysis tolerance; analysis does not alter project |
| FR-07 | Detect screen activity during quiet intervals, including whiteboard drawing and canvas pan/zoom, with webcam masking that follows overlay position changes | Silent typing and silent whiteboard fixtures marked keep/review; webcam-only movement (including a moving overlay) and cursor blinking tested separately |
| FR-08 | Review suggestions with reason, range, preview, approve/reject/adjust | No suggestion is applied until explicit approval; bulk approval excludes protected and unresolved segments |
| FR-09 | Text overlays with content, font, size, color, background, placement and duration; added by drag-and-drop from an overlay library (title, lower-third, label templates) | Overlay appears only in specified output interval; preview/export match for supported fonts |
| FR-10 | Image/diagram overlays with scaling, opacity, position, full-screen option; added by drag-and-drop from the overlay library or from Finder | PNG/JPEG and safely rasterized SVG supported; preview/export placement matches |
| FR-11 | Export MP4 H.264/AAC; original-size or 1080p preset, progress and cancel | Output playable with correct duration and A/V sync; cancellation leaves no completed-file claim |
| FR-12 | Job queue and diagnostics | Failed tasks give actionable errors, logs and retry; app remains responsive |
| FR-13 | Audio normalization and optional noise reduction | No clipping introduced in test fixtures; user can disable processing |
| FR-14 | Local timestamped Hindi/English/Hinglish transcription | Segments align with source timestamps; user can correct transcription |
| FR-15 | Optional AI retake/repetition detection | Validated structured suggestions reference real transcript spans; no invented timestamps applied |
| FR-16 | Captions, shapes, arrows, overlay fades and coding speed-up | User controls timing and preview; original speed retained by default |
| FR-17 | Optional AI-generated visuals | Preview editable diagram or text before insertion; no automatic publishing |
| FR-18 | Natural language editing agent | Proposes validated operations, requests approval for edits and cannot run arbitrary shell commands |
| FR-19 | Batch projects, intro/outro templates and export presets | Independent job results; failures do not invalidate completed exports |
| FR-20 | Detect and trim the silent start and silent end of every part (§6.1) | Each part gets a start trim (source start → first speech minus lead-in padding) and an end trim (last speech plus tail padding → source end). No speech syllable is removed. Screen activity inside an edge region makes that trim review-only. Trims are shown per part, adjustable, and undoable individually |
| FR-21 | Order parts and auto-join the trimmed parts | Numeric file-name sorting (12.2 before 12.10); ambiguous order (gaps, duplicates, mixed names, conflicting creation times) asks for confirmation. Joined duration equals the sum of retained ranges within one output frame (CFR). No audible click at joins; A/V sync within 50 ms at every join |
| FR-22 | Course preset: teaching audio track(s), screen/webcam layout, analysis profile, edge-trim padding, intro/outro media, export preset | New project from a preset reproduces all settings; changing a preset never alters existing projects silently (versioned) |
| FR-23 | Every automatic or suggested edit has its own ID and is reversible on its own | User can undo one trim/cut from an automatic batch without re-running analysis or affecting the others; undo history and the cut report reflect it |
| FR-24 | Potential measurement report on raw recordings | For a set of raw lectures, report edge-silence duration per part, eligible mid-lecture pauses by length, and retake candidates. Used to tune edge-trim padding and to set realistic time-saving targets; no edits applied |
| FR-26 | Export settings dialog (UI_DESIGN §6) | Resolution (original/1080p/720p/custom, aspect preserved), FPS (source/30/60), codec H.264 (HEVC optional), quality presets or bitrate, hardware (VideoToolbox) or software (x264) encoder with automatic fallback, AAC bitrate, range (all/in–out/selected parts), destination and file name, cut report toggle, size/disk estimate, saveable presets. Exported file matches the chosen settings (verified by ffprobe) |
| FR-27 | Settings screen (UI_DESIGN §7) | General, editing defaults (fade/transition durations), auto-trim parameters, course presets, export defaults, tool paths/status, cache management, shortcuts; changes persist and apply to new projects; destructive actions confirmed |
| FR-28 | Overlay animations | In/Out animation per overlay: none, fade, slide up/left, zoom (scale 0.85↔1), blur (blurred↔sharp cross-dissolve) (typewriter P1), with duration (default 250 ms in / 200 ms out); previewed live; export matches preview timing within one output frame on CFR. Join transitions: crossfade, black fade, zoom, blur, cut |
| FR-29 | Silent-pause suggestions (creator decision, Dec 2026; review-only) | Inside a part, stretches with no sustained speech for at least N s (default 3 s; 1–30 s) are listed in Review → Silent pauses, keeping padding (default 0.3 s) around the words; key clicks do not count as speech. Each is applied only after the creator approves it (per item, or an explicit two-click "all"). Settings choose what approving does: A speed-up (2–8×, audio and video) or B cut. C auto cut without review is shown locked until Qualified Auto qualification exists (§18). Undo reverts each application. Detection can be turned off |
| FR-25 | Lecture fades and join transitions (§6.2) | Fade-in from black/silence at the lecture start; fade-out at the end; a short, subtle crossfade at every join between parts. Durations configurable in the course preset; transitions only inside retained edge padding, never over speech; first and last words fully audible. No title card or other overlay is inserted automatically. Preview and export match |

## 6. Smart silence and coding protection

> **Priority note (v1.4):** In the MVP, this analysis is used only for the start/end of each part (§6.1). Cutting silence inside a part is P2, optional and off by default, because the creator splits recordings at long silences. The protection rules below still apply wherever any cut is proposed.

### Analysis pipeline

1. FFprobe identifies audio/video streams and timestamps.
2. Measure each teaching audio stream's loudness distribution first (for example per-second RMS) and estimate its noise floor. Then run FFmpeg silencedetect with a threshold relative to that floor, for example a few dB above the measured floor and always below the speech level. Initial duration/padding hypotheses: minimum 2–3 seconds, 0.5 seconds padding at each boundary. A fixed absolute threshold is not acceptable. The first real sample has a noise floor of about -33 to -37 dBFS, and the former -35 dBFS / 3 s default found zero intervals there (§16.1). Store the measured floor and the derived threshold as analysis evidence.
3. Local Silero VAD identifies speech despite background noise. It is required for M3 on recordings whose noise floor is close to speech level, otherwise optional. Treat disagreement between detectors conservatively.
4. Within candidate quiet intervals, sample screen frames initially at 2–5 fps. Compare regional changes using grayscale pixel differences, changed-tile ratios or similar metrics. Preserve native-resolution crops when small text changes are hard to detect. Mask the webcam overlay wherever it currently is: the overlay can move during a lecture (bottom-left to bottom-right in the first sample), so masking uses per-segment detected or configured layout, not one static region. Suppress periodic cursor blinking. Detect whiteboard activity (strokes, text, shapes, canvas pan/zoom) as teaching activity. A global pan/zoom changes most tiles at once and must be classified as activity, not noise.
5. Optional OCR on ambiguous regions; not required for MVP. Detect code or text changes as supporting evidence, not proof of user intent.
6. Classify ranges; generate suggestions with timestamps, evidence and confidence. Merge nearby ranges carefully, retain padding and subtract protected ranges.

| Speech | Screen activity | Default decision |
|---|---|---|
| Present | Any | Keep |
| Absent | Sustained code/text change | Keep |
| Absent | Whiteboard drawing, writing, canvas pan/zoom | Keep |
| Absent | Webcam-only motion (teaching region static) | Treat as static screen; webcam is never activity evidence |
| Absent | Mouse movement, loading, uncertain changes | Review |
| Absent | Static screen | Suggest cut, never assume useless |
| Uncertain | Any | Review |
| Any | User protected range | Keep |

Silent reading, build output and paused explanations may still matter. No reliable inference of intent from pixels or audio alone is possible. Keyboard events cannot be recovered directly from prerecorded media. Detection must be calibrated with actual lectures. Default Safe Mode only suggests cuts. Smart Mode may batch-select high-confidence candidates for explicit approval; later Fast Coding Mode suggests 1.5x/2x speed for silent typing, never by default.

### 6.1 Start/end silence trim and join (P0)

Every recorded part normally begins with silence before the creator starts speaking (pressing record, settling, switching windows) and ends with silence after the last sentence (reaching for stop). The editor trims these edges on every part and joins the trimmed parts in order. This is the first automation the product delivers. It is simpler and lower-risk than mid-lecture silence removal, so it ships in the MVP and is qualified separately (§18.1).

Pipeline per part:
1. Loudness pass on the teaching audio track(s): estimate noise floor and speech level (as in §6 step 2).
2. Find the **first speech onset** and the **last speech offset**. Use the floor-relative threshold plus VAD where available. Require sustained speech, initially at least 0.3 s, so a cough, chair noise or mouse click does not count as the start.
3. Proposed retained range = [first onset − lead-in padding, last offset + tail padding]. Initial padding hypotheses: 0.3–0.5 s lead-in and 0.5–1.0 s tail, so the first word's attack and the last word's decay are never clipped. Configurable in the course preset; tune on real recordings.
4. Inspect the screen in the edge regions:
   - If there is teaching activity before the first speech (e.g. typing or drawing with no talking yet), or after the last speech, the trim stops at the start of that activity, or the trim becomes review-only.
   - OBS window switching or stop-recording clicks at the very edges are expected setup noise. They are recorded as evidence, but not alone treated as teaching.
5. Respect protected ranges and recording markers. A protected range inside an edge region shortens the trim.
6. Join the trimmed parts in confirmed order, with no gap added by default. Apply a configurable de-click fade at each join (initial proposal about 10 ms, audio only, boundary-only; creator to confirm the default). The video joins on frame boundaries. Mixed parts are normalized per §10.
7. Report per part: original duration, trimmed start, trimmed end, retained duration and reasons. Show trims on the timeline as individually adjustable and undoable edits (FR-23).
8. Apply lecture fades and the optional title card (§6.2), then export.

Decision policy for edges:

| Edge evidence | Default action |
|---|---|
| Quiet audio, static screen or setup-only actions | Suggest trim (Safe Review); auto-trim after the edge-trim gate passes (§18.1) |
| Speech detected anywhere in the edge region | Keep from that speech onward (start) / up to that speech (end) |
| Teaching screen activity without speech | Keep, or review if uncertain |
| Unreliable audio (missing track, clipped, very high floor) | Keep / report; no automatic trim |
| Part is entirely silent | Do not drop the part; flag for creator review |

Observed on the first sample (§16.1): leading near-silence 1.75 s and trailing near-silence 1.26 s, at -60 to -93 dBFS. This sample appears already trimmed; raw OBS parts are expected to have longer edges and must be measured (FR-24).

### 6.2 Fades, title card and transitions (P0 fades / P1 extras)

Applied on the output timeline after trimming and joining, so they never depend on the source edges.

| Element | Default (proposal, creator to confirm) | Rules |
|---|---|---|
| Lecture fade-in | Video from black and audio from silence over about 1 s at the start of the first part | The retained lead-in padding (§6.1) should cover the fade so the first word starts at or after full volume; if the first word would fall inside the fade, shorten the fade, never trim the word |
| Lecture fade-out | Video to black and audio to silence over about 1 s at the end of the last part | Starts after the last word's tail padding |
| Joins between parts | Light, normal crossfade of about 0.3–0.5 s for video and audio (creator: "halka sa fade, normal, not over"). Starting proposal 0.4 s, tuned by preview | The crossfade must fit inside the retained tail padding of the earlier part and the lead-in padding of the next. If the padding is too short, shorten the crossfade, falling back to the ~10 ms de-click cut. Never overlap speech. The overlap shortens total duration and is shown in the report. Dip-to-black and hard cut remain selectable per preset. No flashy effects (wipes, zooms, spins) |
| Title card / text | **Never automatic.** The creator drags a title or text template from the overlay library when wanted | Templates may prefill text from the file name ("12.1 BeansScope Masterclass" → "BeansScope Masterclass") for convenience; Devanagari-capable fonts; placement must not cover the teaching region (§18.6) |
| Intro/outro clips (P1) | From the course preset | Joined before the first part / after the last part, with the same fade rules |

Implementation: FFmpeg `fade`/`afade` (and `xfade`/`acrossfade` for optional transitions) on the compiled output timeline. Title text is rasterized with the shared layout rules so preview and export match. Fades and titles are reversible edit operations (FR-23) with their settings saved in the project and course preset.

## 7. Timeline and visual editing

Use a non-destructive edit decision list (EDL). Source clips reference immutable media assets and source-time intervals. Timeline positions refer to output time. Cuts split or shorten references rather than modifying files. Use integer microseconds or rational timestamps internally; treat variable frame rate explicitly. Track ordering defines visual stacking.

Tracks: primary video/audio, optional audio, images/diagrams, text/captions. MVP supports one sequential primary video track and multiple timed overlays; arbitrary multicam is not required. Users drag overlays, resize, set timing and choose font/color/background. Overlays can cover the full frame or be positioned over video. Audio continues under a full-screen image unless user edits it.

Ripple edits must have deterministic overlay behavior: clip-anchored overlays follow their clip, timeline-anchored overlays stay at absolute output time; warn when a cut intersects an overlay. Save both anchor mode and timing. Use shared normalized coordinates, font assets and layout rules for preview and export. Rasterize complex text/diagrams to transparent PNG when necessary for visual parity. Provide font fallback for Devanagari/Hinglish.

## 8. Architecture

```mermaid
flowchart TD
  UI[React / TypeScript UI] --> IPC[Tauri typed commands and events]
  IPC --> Core[Rust application and timeline engine]
  Core --> DB[SQLite project metadata]
  Core --> Jobs[Bounded job manager]
  Jobs --> FF[FFmpeg / FFprobe sidecars]
  Jobs --> VA[Local screen and audio analysis]
  Jobs --> STT[Optional whisper.cpp]
  Core --> AI[Optional provider adapters]
  FF --> Out[Proxy / preview / MP4 export]
  VA --> Core
  STT --> Core
  AI --> Core
```

Proposed stack: Tauri 2, React, TypeScript, Tailwind/shadcn UI, Zustand, Konva or Canvas for overlays, Rust, SQLite, FFmpeg/FFprobe, optional whisper.cpp and Silero VAD. Choose exact compatible dependency versions when implementing; this PRD does not verify latest package versions. Use native Rust image processing initially; add OpenCV only if needed. Bundle per-platform sidecars or verify installed binaries; model downloads are optional and explicit. Review all binary, codec, font and model licenses before distributing commercially.

### Rust modules

- `project`: persistence, migrations, relinking media, autosave.
- `timeline`: EDL operations, validation, undo/redo, source/output mapping.
- `media`: probing, thumbnails, proxies, metadata and cache.
- `analysis`: silence, screen activity, optional VAD and candidate classification.
- `render`: filter graph compilation, export presets, progress and cancellation.
- `jobs`: bounded concurrent tasks, subprocess lifecycle, logs and retries.
- `transcription`: local model management and timestamped results.
- `ai`: optional provider adapters and schema validation.
- `commands`: narrow IPC interfaces; frontend never executes arbitrary FFmpeg or shell text.

### IPC contract (proposed)

`create_project`, `open_project`, `import_media`, `apply_edit`, `undo_edit`, `redo_edit`, `start_analysis`, `list_suggestions`, `resolve_suggestion`, `start_export`, `cancel_job`, `get_job_status`.

Events: `job_progress`, `job_completed`, `job_failed`, `project_changed`. Return typed errors and job IDs; long-running commands must not block the UI thread.

## 9. Data model

| Entity | Key fields |
|---|---|
| Project | id, name, schema_version, settings, created_at, updated_at |
| MediaAsset | id, project_id, path, fingerprint, duration_us, stream_metadata |
| Track | id, project_id, kind, order, muted, locked |
| Clip | id, track_id, asset_id, source_in_us, source_out_us, timeline_start_us, speed |
| Overlay | id, track_id, kind, start_us, end_us, anchor_mode, anchor_clip_id, style_json, asset_id |
| ProtectedRange | id, asset_id, start_us, end_us, reason |
| Suggestion | id, asset_id, start_us, end_us, type, confidence, evidence_json, status, revision |
| TranscriptSegment | id, asset_id, start_us, end_us, text, language |
| LayoutSegment | id, asset_id, start_us, end_us, region_kind (teaching/webcam/ignore), shape, normalized_rect, origin (detected/profile/user), detector_version |
| RecordingMarker | id, asset_id, time_us, kind, label, origin (container chapter/user) |
| CoursePreset | id, name, version, teaching_audio_rule, layout, analysis_profile_id, edge_trim_settings, intro_asset_id, outro_asset_id, export_preset_id |
| EditOperation | id, revision_id, kind (trim_start/trim_end/cut/join/…), origin (user/suggestion/auto), suggestion_id, params, reverted_by_operation_id |
| LabelSet / Label | Ground-truth intervals (MUST_KEEP/SAFE_REMOVE/AMBIGUOUS + category) per asset, annotator, version, split (calibration/held-out) |
| BaselineSession | Timed manual editing session per lecture (active minutes, tool, notes) for time-reduction measurement |
| EditRevision | id, project_id, parent_id, operations_json, created_at |
| Job | id, project_id, type, status, progress, error, output_path |
| ExportPreset | id, name, resolution, fps_policy, codec, quality, audio_settings |

Foreign keys enabled; transactional edits; schema migrations and project backup. Never store API keys in SQLite plaintext. Cache files separate from project metadata. Suggestions are tied to source ranges and revision; stale suggestions must be revalidated after timeline changes.

## 10. Rendering and performance

- FFmpeg stream copy only where codecs, parameters and keyframe boundaries permit; otherwise re-encode for accurate cuts. Overlays usually require video encoding.
- Normalize mixed input dimensions, FPS policy, pixel format and audio sample rate as needed; preserve aspect ratio without stretching. Handle missing audio with silence when appropriate.
- Use proxy video for unsupported or expensive previews; keep source assets for final export. Generate thumbnails and waveform summaries incrementally.
- Default proposed export: MP4, H.264/AAC, original resolution or 1080p, quality-oriented encoding. Hardware acceleration optional with software fallback; benchmark actual device.
- Use FFmpeg progress protocol, bounded worker pool, disk space checks and temporary output followed by atomic finalization where supported. Cancel process tree cleanly.
- No full-video RAM loading. Target <2 GB incremental app memory for a 60-minute 1080p baseline workflow, subject to hardware/model benchmark; measure external processes too. Rendering time is not guaranteed.
- Test 60 and 180 minute recordings, mixed codecs, variable FPS, corrupt input, missing files, disk full, interrupted export and long paths.

## 11. AI design and costs

Local transcription is optional and uses whisper.cpp; model size and hardware determine speed and accuracy. Chunk long transcripts with overlap, preserving source timestamps. Provider adapters may support Claude, Gemini, OpenAI or local models. Send only selected transcripts/context after explicit user approval; no raw video upload by default.

AI returns structured proposals such as `{asset_id, start_us, end_us, action, reason, confidence}`. Validate ranges, revision, overlaps, protected content and action allowlist. Confidence is a ranking hint, not calibrated probability. Never accept AI-generated shell commands. AI visual output should be sanitized and rasterized or rendered from a constrained schema; review factual content before insertion.

Local editing and analysis have no mandatory per-video API fee. Electricity, hardware, storage, optional model/API usage and development subscriptions are excluded. Cloud providers' current rates and transcript token counts must be measured before offering a cost estimate; display usage and budget limits in settings. No cloud dependency for MVP.

## 12. UX and screens

- Home/project library: recent projects, new project, missing media recovery.
- Editor: media bin left, preview center, inspector right, timeline bottom, analysis and transcript tabs.
- Review panel: chronological suggestions, reason, source preview with context, approve/reject/adjust/protect controls.
- Overlay inspector: text/image style, time range, placement and drag handles.
- Export dialog: resolution, quality, destination, estimated disk needs, progress and cancellation.
- Settings: local tools/models, privacy, analysis thresholds, optional AI provider and budget.
- Overlay library panel: title, lower-third, label and callout templates, plus images/diagrams; drag onto the preview or timeline to place; nothing is inserted automatically.

**The full, binding UI specification is in UI_DESIGN.md:** a professional dark editor layout (media/overlays/transitions/review tabs, program preview, context inspector, multi-track timeline), export dialog, settings, shortcuts and the Build 1 UI scope.

Keyboard shortcuts for playback, split, undo/redo and save. Visible focus, readable contrast, scalable UI, confirmation for destructive project/cache actions. Source files cannot be deleted by editor actions.

## 13. Security, privacy and reliability

Restrict Tauri capabilities and file access to user-approved paths; avoid broad shell permissions. Use argument arrays rather than shell interpolation; validate paths, sanitize filter inputs and untrusted SVG, and limit output overwrite to explicit approval. Store provider secrets in OS credential store or equivalent secure storage; redact logs. No telemetry by default. Local project delete does not delete originals. Verify binary/model integrity and platform compatibility. Signed installers and updates are a distribution milestone. MVP targets macOS on Apple Silicon first. The development and creator host is an Apple M2 Pro with 16 GB RAM; the creator's formal sign-off on this as the release platform is pending. Windows/Linux portability is tested subsequently.

## 14. Release roadmap and gates

| Milestone | Deliverable | Exit gate |
|---|---|---|
| M0 | Tauri shell, FFmpeg probe/export spike, representative recording fixtures | One real lecture imports and exports with correct A/V |
| M1 | Projects, preview, EDL, cut/join, undo/redo, part ordering, start/end silence trim + auto-join (Safe Review) | Manual 60-minute lecture editing end-to-end; multi-part lecture trimmed and joined with no clipped words |
| M2 | Text/image overlays and robust export | Preview/export comparison passes |
| M3 | Core workflow hardening: VAD-backed speech onset/offset, edge screen checks, fades and title card, approval queue, offline MVP. Mid-lecture silence detection only as an optional add-on (P2) | Multi-part lectures trimmed, joined and faded with no clipped words; protected/edge-activity tests pass; MVP usable offline |
| M4 | Whisper, transcript, audio enhancement, optional AI suggestions | Real Hinglish recordings reviewed; no unapproved cuts |
| M5 | Visual generation, batch workflows and natural language agent | Structured operations validated; cost controls and review work |
| M6 | Packaging and commercial readiness | Platform tests, licenses, signed release/update plan |

No calendar delivery estimates are committed without team capacity and hardware details.

## 15. Acceptance test suite

| Scenario | Expected result |
|---|---|
| Join three clips with compatible streams | Correct order, duration and A/V sync |
| Parts named 12.1 … 12.10 imported in random order | Ordered numerically (12.2 before 12.10); user confirms |
| Each part has 5 s silence at start and 4 s at end | Start/end trims proposed per part with padding; first and last words fully audible; joins click-free |
| Part starts with silent typing before first speech | Start trim stops at typing onset or becomes review-only; typing never removed |
| Cough or click in the leading silence | Not treated as speech onset; trim continues to real first speech |
| Entirely silent part | Not dropped; flagged for review |
| Undo one start trim from an automatic batch | Only that trim reverts; others unchanged; no re-analysis |
| Lecture fade-in/fade-out on joined parts | Fade from black/silence at start, to black/silence at end; first and last words fully audible; preview and export match |
| First word falls within 1 s of the trimmed start | Fade shortened; word never trimmed or faded |
| Default export of a multi-part lecture | No title card or overlay appears unless the creator placed one |
| Title template dragged onto the timeline | Appears at the dropped time and position, editable, Devanagari-capable; preview and export match |
| Join where part A ends 1.26 s after the last word and part B starts 1.0 s before the first word | Subtle crossfade fits in the padding; both words fully audible; no click |
| Join where the padding is shorter than the crossfade | Crossfade shortened, or de-click cut; speech never overlapped |
| Mid-lecture silence feature left at default | No cuts inside parts; only start/end trims, joins and fades |
| Join clips with different FPS or resolution | Predictable normalization, no stretching or broken audio |
| Split between keyframes | Accurate cut after re-encoding when required |
| Silent typing for 30 seconds | Keep or review; never auto-remove |
| Silent whiteboard drawing/writing for 30 seconds | Keep or review; never auto-remove |
| Silent whiteboard canvas pan/zoom | Classified as activity; keep or review |
| Webcam overlay changes position mid-lecture | Mask follows the overlay; its motion never counts as screen activity |
| Recording with noise floor near -35 dBFS | Adaptive threshold still finds true pauses; no speech classified as silence |
| OBS chapter markers present (Hybrid MP4) | Markers imported with source timestamps; used as evidence only, never as an automatic cut |
| Multiple OBS audio tracks | All tracks listed; user selects teaching track(s); analysis uses only those |
| Silent static slide reading | Suggest only; educator may protect |
| Webcam moves but code region static | Webcam not treated as coding evidence |
| Cursor blink or build loading | Not classified as confirmed typing; review if uncertain |
| Text overlay after ripple deletion | Anchor policy applied; preview/export consistent |
| Hindi text and transparent diagram | Legible output with matching positioning |
| Cancel long export; restart app | No false success; project remains intact; retry available |
| API disabled or network unavailable | Basic editing and local analysis remain functional |
| AI proposes out-of-range or protected cut | Rejected by validation |
| Media missing or moved | Relink workflow; no silent corruption |

Benchmark against 10 representative lectures including screen-only, webcam+screen, Hindi/Hinglish, silence, retakes and varied microphones. Record false cut suggestions, missed idle intervals, active editing time, export time, peak memory and sync errors. Proposed target for A/V sync in synthetic fixtures: within 50 ms; confirm on representative recordings.

## 16. Risks and open decisions

- Partly resolved (see §16.1): primary OS (macOS, Apple Silicon), hardware (M2 Pro, 16 GB) and one recording profile. Still unknown: storage capacity, the full range of OBS settings across courses, IDE/terminal lecture layouts, and whether the sample is raw OBS output.
- Silence and visual heuristics are imperfect; prioritize content preservation over maximum trimming. Keep review mandatory.
- Preview/render parity and long-video seeking are technical risks; prototype before building an elaborate UI.
- Commercial FFmpeg build licensing, codecs, bundled fonts/models and installer signing require separate review.
- Product name, commercial model, optional provider and performance targets are proposals, not user-approved commitments.
- Automatic export without individual cut review is a required production goal, gated by measured accuracy; MVP requires explicit approval; hands-off mode is a mandatory subsequent production release gate (Section 18).
- If the creator speaks with few or no pauses of 2 seconds or longer, the dead-air removal potential may be small. Time savings may then come mainly from joining, retake removal and trimming the start and end. **Resolved in v1.4:** the creator confirmed that long silences are handled by splitting recordings into parts, so the main time saving comes from automatic start/end trimming, joining and fades. Mid-lecture silence removal is P2 optional. FR-24 still measures raw edge silence to tune padding and set the time-saving baseline.

### 16.1 Observed recording profile (evidence, 12 Dec 2026)

Measured with `ffprobe`/`ffmpeg` on one creator-supplied sample, "12.1 BeansScope Masterclass.mp4" (lecture part 1, 8 min 36 s). The source file was not modified. This is one sample: treat it as a starting profile, not a specification of all recordings.

| Property | Observed | Consequence |
|---|---|---|
| Host | macOS, Apple M2 Pro, 16 GB RAM; ffmpeg/ffprobe, Rust, Node 24 installed | macOS on Apple Silicon is the first target |
| Recorder | OBS (creator statement) | Expect MP4, Hybrid MP4 or MKV; possible multiple audio tracks; optional chapter markers |
| Container / video | MP4, H.264 High@4.0, 1920×1080, 30/1 fps CFR, yuv420p bt709, ~1.0 Mbps video | Native WebView preview is likely; frame-grid cuts are possible |
| Keyframe interval | 1.9 s (57 frames) | Good seek granularity; stream copy cannot hit arbitrary cut points, so re-encode for accurate cuts |
| Audio | 1 track, AAC-LC 48 kHz stereo, 192 kbps, named "Track1" | Single teaching track in this sample; multi-track selection still required for OBS |
| Chapters | None | OBS chapter markers not used yet |
| Muxer tag | Lavf (FFmpeg); total ~1.2 Mbps | Possibly remuxed or re-encoded after OBS: **confirm whether this is raw OBS output** before using it for silence calibration |
| Loudness | Mean -25.5 dBFS, peak 0.0 dBFS; most per-second RMS values from -37 to -20 dBFS | Noise floor is close to the old fixed threshold; peaks reach 0 dBFS, so check for clipping in normalization tests |
| Silence (silencedetect) | -35 dB/3 s: 0 intervals; -30 dB/1 s: 15; -25 dB/1 s: 19; ≥2 s minimum at -30 or -25 dB (and therefore also at -35 dB): 0 | Fixed defaults fail; adaptive threshold plus VAD required; dead-air potential may be small (see risk above) |
| Layout | Full-screen Excalidraw whiteboard, Hinglish in Roman script; circular webcam with yellow border, bottom-left at 0:10, bottom-right at 4:20 and 8:20; canvas zoom changes (128%→141%→103%) | Dynamic webcam mask; whiteboard activity is protected teaching content |

**Part 2 (12.2.mp4, 7 min 24 s), measured 12 Dec 2026:**

| Property | Observed | Consequence |
|---|---|---|
| Format | Identical to part 1: H.264 High 1080p30 CFR, GOP 1.9 s, AAC 48 kHz stereo "Track1", Lavf muxer, no chapters | Parts 1 and 2 can be joined without resolution/FPS/audio normalization |
| Edges | Start near-silence 0–1.0 s (-53 to -79 dBFS); end near-silence 442.1–444.0 s (~1.9 s) | Short edges again; enough padding for a ~0.4 s join crossfade without touching speech |
| Mid-part silence | One ≥2 s pause at -30 dB: 3:59.9–4:03.1 (3.1 s). Screen shows the creator running the program, with terminal output appearing ("Project started", "Process finished with exit code 0") | Confirms the v1.4 decision: silence inside a part is teaching time (here, waiting for program output) and must not be cut |
| Layout | IntelliJ IDEA (Java/Spring code + Run console); circular webcam bottom-right | Part 1 is whiteboard and part 2 is IDE, so a join can cross a full scene change; the subtle crossfade softens it |
| File naming | "12.1 BeansScope Masterclass.mp4" vs "12.2.mp4" | Order by the leading number; the lecture title appears only in part 1's name |

**Part 3 (12.3.mp4, 7 min 25 s), measured 12 Dec 2026:**

| Property | Observed | Consequence |
|---|---|---|
| Format | Identical to parts 1–2 (H.264 High 1080p30 CFR, GOP 1.9 s, AAC 48 kHz stereo, Lavf) | All three parts join without normalization |
| Start edge | Near-silence 0–0.84 s, with a short 0.25 s blip (-28 dBFS) at 0.75 s before speech settles at ~1.25 s | Validates the minimum-speech-run rule: a short blip must not be taken as the start (or must be kept with padding, never clipping speech) |
| End edge | Silence 441.46–444.78 s (3.3 s), static screen | Clear safe end trim; longest edge seen so far |
| Mid-part pauses | 3:04.4–3:06.9 (2.5 s): **silent typing** of `//desired code` in IntelliJ, yet whole-frame mean difference ≈ 0.02–0.06, indistinguishable from a static screen. 3:15.8–3:17.9 (2.0 s): visible screen change | Whole-frame metrics cannot detect single-line typing. Tile-based, high-resolution change detection (§6 step 4) is mandatory for any mid-part cutting. This further confirms that mid-part silence must not be cut by default |
| Layout | IntelliJ code editor; webcam bottom-right | Same as part 2 |

**Open questions closed with Build 1 defaults (creator may change any of them in Settings):**
- Raw vs processed: treat the samples as delivered input. Edge padding defaults to 0.4 s lead-in / 0.8 s tail and is tuned once raw OBS parts are measured.
- Lecture fades: 1.0 s fade-in and fade-out. Joins: crossfade 0.4 s. Title cards: never automatic.
- Platform: macOS on Apple Silicon for Build 1.
- OBS chapter markers: imported if present; adoption for retakes is optional and not needed for Build 1.
- Lecture 12 = parts 12.1, 12.2, 12.3 (total ≈ 23 min 25 s before trims).

## 17. Definition of done for MVP

An educator can import multiple lecture parts, have them ordered by file name, have the silent start and end of every part trimmed (reviewed in Safe Review) and the parts joined, get a fade-in at the lecture start and a fade-out at the end, arrange and cut them manually if needed, approve proposed edits, insert text/images, preview, save/reopen, and export a playable MP4 offline. Original media remains unchanged. The acceptance suite passes on the selected primary platform, documented limitations are visible, and the creator validates the workflow on actual lecture recordings.


## 18. Mandatory accuracy-first automation specification (P0 for production automation)

**Priority:** Content preservation > edit correctness > time saved > maximum trimming. Manual editing is an early engineering milestone, not the final product. A production automation release must be capable of importing, analyzing, safely applying eligible cuts, joining and exporting a lecture without requiring approval of every cut. For this creator (v1.4), the required automatic edits are start/end trims, joining and fades. Mid-lecture silence and retake cuts are optional action classes, each with its own gate. Ambiguous regions are retained and reported; they do not block unattended export. This section supersedes earlier statements that all automated cuts must always be manually approved, but only after the production gate passes. Until then, review remains mandatory.

### 18.1 Mandatory measurable release gates

All figures below are proposed acceptance thresholds, not measured performance or guarantees. The creator must approve the labeled evaluation set and targets. Report numerator, denominator, confidence intervals and results by lecture type; never substitute aggregate transcription accuracy for editing accuracy.

| Metric | Production acceptance target |
|---|---|
| Critical teaching-content deletion | Zero observed on held-out tests, including speech, silent typing, demonstrations and intentional reading |
| Protected range deletion | Zero; deterministic invariant checked before every export |
| Automatic cut precision | >=99.5% by event and removed duration; a cut is correct only if its full removed span is labeled safe |
| Safe dead-air recall | >=90% by eligible duration, without lowering safety thresholds (applies only if optional mid-lecture silence removal is enabled) |
| Edge-silence recall | >=90% of labeled SAFE_REMOVE start/end silence removed, without lowering safety thresholds |
| Silent coding protection recall | >=99.9% by labeled duration, with zero critical deletions |
| Retake auto-cut precision | >=99.5% independently; if unqualified, suggestions only |
| Start/end trim precision | >=99.5% of trims remove only labeled SAFE_REMOVE edge time; zero clipped first/last words; qualified independently of mid-lecture silence |
| Active human editing time | >=80% reduction versus timed manual baseline on held-out lectures; include review and fixes |
| Hands-off completion | >=90% of representative lectures trimmed, joined, faded and exported without individual approval, with uncertain material retained |
| Cut accuracy | Within one output frame on CFR fixtures; explicit timestamp tolerance on VFR; no clipped words |
| Audio/video synchronization | <=50 ms drift at start, middle and end of validated outputs |
| Export integrity | 100% of supported acceptance fixtures decode successfully; source files unchanged |

A metric failure blocks release of the affected automation capability. Never loosen protection to meet recall or time savings. Zero observed failures is not proof of zero future risk. For perspective, 600 independent error-free decisions only bound the error rate to roughly 0.5% at 95% one-sided confidence; correlated edits within a lecture reduce effective sample size. Report per-lecture results and uncertainty rather than treating all frames as independent observations.

### 18.2 Mandatory multimodal analysis

- Analyze all audio streams designated as teaching audio; speech activity wins over silence. Combine FFmpeg quiet detection, local VAD and timestamped speech recognition where available. Background noise, whispers, keyboard sounds and accented Hinglish must be tested. Missing or unreliable evidence means KEEP, not CUT.
- Identify screen and webcam regions using a creator-configured layout plus per-segment detection; support layout changes within one recording (the webcam overlay moves in observed footage), full-screen slides and whiteboards. Compare screen tiles at sufficient resolution to capture single-character edits; use adaptive sampling, cursor suppression and OCR/text-change evidence where helpful. Do not equate mouse movement, animation or webcam motion with typing. If the teaching region is unknown, disable unattended visual-dependent cuts.
- Protect coding bursts including pauses between keystrokes, terminal commands, autocomplete, scrolling, debugger steps, browser demonstrations, terminal output, builds and application loading. Protect whiteboard sessions the same way: strokes, typed text, shape edits, canvas pan/zoom and the pauses between them. Retain surrounding context. Static slides and silent reading cannot reliably be distinguished from idle footage without context or a trusted recording marker.
- Use speech and screen context before and after candidates (initially 5–15 seconds, tunable); preserve natural pauses and sentence boundaries. Never remove a complete explanation just because it resembles a previous sentence.
- Recording integration: OBS (30.2 and later) can write chapter markers into Hybrid MP4 from a hotkey. Import chapters from any source file and store them as timestamped recording markers. A creator-adopted convention (e.g. "marker = discard previous take") is strong evidence for retake suggestions. Under §18.3 it still requires qualification before automatic cuts. Other explicit retake/idle markers or privacy-preserving activity events may be added later with consent. Never assume historical keyboard events are available in prerecorded footage.

### 18.3 Decision policy and safe automation

| Evidence | Default production action |
|---|---|
| Speech, meaningful screen changes, protected range | KEEP |
| Silent start before first speech / silent end after last speech, no teaching activity, reliable audio | AUTO TRIM after the edge-trim gate passes; otherwise suggest (§6.1) |
| Quiet + static screen but possible reading, waiting or thinking | KEEP / report |
| Conflicting evidence, missing streams, low quality, unknown layout | KEEP / report |
| Confirmed non-teaching idle interval, calibrated rule passes and context safe | AUTO CUT after qualification |
| Repeated phrase without clear discarded take | KEEP / suggest |
| Explicit retake evidence, replacement covers the same content, no unique demo lost | AUTO CUT only if independent retake qualification passes; otherwise suggest |
| Explicit user-approved range or correction | Apply validated edit, respecting protection and undo |

Confidence scores from LLMs are not probabilities. Calibrate thresholds using labeled data by action class; never auto-apply on raw model self-confidence alone. Require positive evidence of dispensability, not simply absence of activity. Preserve 0.5 seconds boundary padding initially and expand when speech alignment is uncertain. Validate source timestamps, split/merge behavior, overlaps, protected ranges, media fingerprint and timeline revision before applying an edit. No automatic speed changes or overlays covering code by default.

### 18.4 One-click production workflow

1. Import ordered clips or select a lecture folder; order parts by numeric file name and confirm uncertain ordering rather than guessing. Trim the silent start/end of every part (§6.1) before joining. Reuse per-course microphone, screen layout, intro/outro and export profiles.
2. Probe, analyze, generate a rough cut and run deterministic safety checks.
3. Apply qualified automatic edits in a reversible revision; keep everything uncertain. Generate concise report with cut reasons, timestamps, retained ambiguities and before/after duration.
4. Export using validated settings, run media integrity checks, and finalize only on success. User may inspect report and undo individual edits without repeating analysis.
5. Batch queue isolates failures, resumes safely and never overwrites source files. API timeout, missing model or low disk space triggers conservative fallback or a clear failed job; no silent partial success.

Mandatory modes: Safe Review (development default); Qualified Auto (available only after release gate and explicit user opt-in); Manual. An optional strict review setting remains available. User may inspect uncertain ranges, but no individual approval is required for qualified auto cuts. Export without cuts is preferable to deleting useful content, but does not count as successful trimming if recall targets fail.

### 18.5 Ground truth and testing protocol

- Collect at least 30 representative lectures (approximately 30 hours) initially; split by lecture/course into calibration and held-out sets (at least 10 held-out lectures). Expand until evidence supports each release threshold, including sufficient independent eligible cut decisions. Never tune on the held-out set; create a fresh holdout after tuning.
- Annotate source-time intervals as MUST_KEEP, SAFE_REMOVE, or AMBIGUOUS; label coding, speech, retake, dead air, reading, loading and screen-layout changes. Creator adjudicates disagreement; ambiguous is never ground truth for automatic deletion. Store labels locally as versioned label sets (annotator, version, calibration/held-out split, media fingerprint). Store timed manual editing baselines per lecture so time reduction can be computed. Both stay out of git.
- Include Hindi/Hinglish/English, different microphones, long typing bursts, tiny code changes, static explanations, compiler errors, terminal output, background noise, missing audio, mixed FPS, webcam, intentional pauses and interrupted processing. Test adversarial cases: repeated legitimate examples, code undo/redo, quiet speech and cursor-only changes.
- Compare automatic output against labels and manual reference; track event precision, duration precision, recall, boundary errors and critical misses. Measure active editing time separately from compute time. Save anonymized/local reports, model versions, rule versions, threshold profile and hardware details.
- Run unit tests for timestamp mapping, protected-range subtraction and EDL invariants; property tests for edits and undo; integration tests with real FFmpeg; golden preview/export fixtures and end-to-end long-video tests. Requalify affected automation after model, threshold, encoder or detector changes.

### 18.6 Visual and text correctness

Manual text/image/diagram overlays remain mandatory. AI-generated visuals are optional suggestions unless separately qualified; verify technical facts, spelling, code visibility, timing and Hindi font rendering. Use safe zones and collision checks against teaching regions; do not cover code or terminal output without approval. Preview and export share positioning and typography; visual overlays must appear within one output frame of specified boundaries on CFR fixtures. Preserve original audio unless explicitly changed.

### 18.7 Operational requirements and release blockers

- Persist analysis evidence, edit revisions, configuration/model versions and a machine-readable cut report. Cache by media fingerprint and analysis version; invalidate on changes. Allow correction feedback to adjust local profiles only through versioned, tested calibration, not uncontrolled self-learning.
- Run bounded background jobs with progress, cancellation, restart recovery, disk-space checks and atomic final outputs. Verify expected duration, stream presence, decode integrity and sync using test fixtures; container metadata alone cannot prove semantic correctness.
- Core detection and rendering remain local and offline; optional cloud analysis sends only authorized transcript/context. Cost caps and clear provider fallback are required.
- Hardware, primary OS, representative recordings and approved ground truth are prerequisites to claim performance. No real lecture benchmark has yet been run. Commercial binary/model licensing remains unresolved.
- Ship manual editor early, then qualify silence automation, then retake automation independently. Do not advertise hands-off editing until the relevant gates pass. Monitor correction rates locally and allow immediate rollback to Safe Review after regressions.

### 18.8 Updated production definition of done

A creator can place one-hour raw lectures in a folder, select a saved course preset and initiate batch processing. Qualified edits are applied automatically, silent coding and teaching content are protected, uncertain segments remain intact, and validated MP4s plus reversible edit reports are produced. The creator reviews only exceptions or performs optional spot checks. All applicable accuracy, time-saving, reliability and export gates pass on held-out recordings on the chosen platform. Unqualified features remain clearly labeled review-only.
