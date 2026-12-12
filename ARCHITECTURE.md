# Substring Video Studio — System Architecture
Version 2.0 | **FINAL for Build 1** | Companion to PRD v2.0 and UI_DESIGN.md v1.0 | Implementation contract

## 1. Authority and boundaries
PRD.md section 18 governs production automation; earlier review-only rules govern the initial MVP. This document selects implementation defaults, not verified performance. Build a local-first single-user desktop app. No server, mandatory account, or cloud dependency. First target: macOS on Apple Silicon (dev/creator host: M2 Pro, 16 GB; WKWebView is the preview runtime). Formal release-platform sign-off pending. Size resource budgets for 16 GB total RAM shared with the OS, other apps and FFmpeg child processes. Windows/Linux packaging follows platform verification.

## 2. Stack and component boundaries
Tauri 2, React/TypeScript, Tailwind/shadcn, Zustand, Konva/Canvas, Rust, SQLite (rusqlite with migrations), FFmpeg/FFprobe sidecars, whisper.cpp, local Silero VAD via a compatible runtime, native Rust image processing. Select and pin compatible versions at M0; record licenses and checksums. Optional provider adapters for Claude, Gemini, OpenAI and local models.

```mermaid
flowchart TD
 UI[React editor and batch UI] --> IPC[Typed Tauri commands]
 IPC --> APP[Rust application services]
 APP --> EDL[Pure timeline and policy engine]
 APP --> DB[(SQLite metadata)]
 APP --> JOB[Persistent bounded job manager]
 JOB --> MEDIA[FFprobe / FFmpeg]
 JOB --> ANALYSIS[Audio / VAD / screen / OCR]
 JOB --> STT[Local Whisper]
 JOB --> AI[Optional structured LLM adapter]
 ANALYSIS --> POLICY[Evidence and safety policy]
 STT --> POLICY
 AI --> POLICY
 POLICY --> EDL
 EDL --> RENDER[Render plan compiler]
 RENDER --> MEDIA
 MEDIA --> OUTPUT[Validated temporary MP4 / final output]
 JOB --> IPC
```

## 3. Repository layout
```
src/features/{projects,media,player,timeline,overlays,analysis,review,batch,export,settings}/
src/{components,stores,ipc,types}/
src-tauri/src/{commands,app,domain,project,timeline,media,analysis,transcription,ai,policy,render,jobs,storage}/
src-tauri/migrations/
src-tauri/binaries/            # platform-specific verified sidecars; not committed if large
contracts/                    # JSON schemas and generated TS bindings
fixtures/{synthetic,annotations}/
tests/{integration,e2e,benchmarks}/
```
Domain modules have no UI, database, network or subprocess dependencies. Application services orchestrate ports implemented by adapters. Rust owns authoritative state; UI caches snapshots and sends operations with expected revision. No raw shell command endpoint.

## 4. Timeline contract
Use signed 64-bit integer microseconds, nonnegative validated, half-open intervals [start,end); JSON numbers restricted to JS safe integer range. Source time relative to normalized media presentation origin, preserve original stream time bases/start PTS in metadata. No float timestamps for persisted positions. Speed stored as positive rational; output duration computed with checked rational rounding and consistent boundary rules. CFR exports quantize boundaries to output frame grid; VFR uses actual PTS and declared tolerance. Audio sample rounding separately tracked. One sequential primary AV track, optional audio and overlay tracks. Clip IDs identify individual uses of a source. Overlays have explicit timeline or clip anchors; clip-relative output time and split/ripple handling deterministic; warn on orphan/intersection. Source protection applies to all clip occurrences. Revision snapshots immutable; undo/redo moves head transactionally and new edits branch. Stable IDs and deterministic rendering order. Never mutate input media.

## 5. Typed IPC
Use serde DTOs and generated TS types or schema contract tests. Every mutation accepts project_id + expected_revision_id, returns new revision and summary or typed error. Examples:
- create_project(name), open_project(id), import_media(project_id, paths), relink_media(asset_id,path)
- apply_edit(project_id, expected_revision_id, operation), undo_edit, redo_edit, set_protection
- start_analysis(project_id, revision_id, profile_id), list_suggestions(run_id), resolve_suggestion(id, expected_revision_id, decision)
- start_export(project_id, revision_id, preset_id, destination), start_batch(manifest), cancel_job(id), get_job_status(id)
Events job_progress, job_completed, job_failed, project_changed contain job/project ID and monotonic sequence; UI rehydrates from DB after reconnect. Progress includes stage and optional fraction; unknown progress is indeterminate. Errors: INVALID_RANGE, STALE_REVISION, PROTECTED_RANGE, MEDIA_CHANGED, UNSUPPORTED_CODEC, MISSING_MODEL, DISK_FULL, TOOL_FAILED, CANCELLED, POLICY_NOT_QUALIFIED. Long tasks return job ID immediately.

## 6. Media and preview pipeline
Probe once and cache by verified fingerprint and tool version. Record streams, rotation, VFR, dimensions, audio channels, duration, color metadata and timestamps. Initial import supports supported MP4/MOV/MKV codecs; distinguish container from codec. Use local scoped media playback and proxies when native webview decode fails. OBS specifics: WKWebView cannot play MKV, so MKV H.264/AAC gets a stream-copy remux to an MP4 preview proxy in managed cache (fast, lossless, timestamps preserved). Export always reads the original. Probe and store every audio stream with index, name/title and channel layout; the course profile records which streams are teaching audio. Read container chapters (`ffprobe -show_chapters`) into recording markers. Record keyframe interval to decide stream-copy eligibility; the observed sample uses a 1.9 s GOP, so accurate cuts re-encode. Generate waveform envelope and thumbnails incrementally; virtualize timeline. Preview maps output position to source clip and applies same overlay layout as render. Proxy timestamps must map back to source. For complex preview use short rendered segments; do not claim frame-accurate interactive playback until tested. Preserve original resolution where possible, aspect ratio, readable code, and audio sync.

## 7. Analysis pipeline
1. Preflight: fingerprints, selected teaching streams, versioned course profile, recording markers. Layout pass: sample low-rate frames across the whole asset and detect overlay regions (webcam: e.g. bordered circle/rectangle at stable size) and their position changes. Emit layout segments [start,end) with normalized rects; profile-configured or user-corrected regions override detection. Layout uncertainty is evidence for KEEP.
2. Audio: first a streaming loudness pass (per-second RMS histogram) estimating noise floor and speech level per teaching stream. Then silencedetect with a threshold derived from that floor (never a fixed absolute dBFS; the old -35 dBFS/3 s default found zero intervals on the first real sample, whose floor is about -35 dBFS). Then local VAD (required when the floor-to-speech gap is small) and optional timestamped ASR. Persist floor, derived threshold and detector versions as evidence. Speech evidence or detector disagreement protects content.
3. Screen: sample candidate intervals at 2–5 fps initially, use high-resolution text-region tiles/adaptive sampling to capture single-character edits, apply the active layout segment's webcam mask, distinguish cursor blink and mouse from code changes. Classify whiteboard strokes/text/shape edits and global canvas pan/zoom (most tiles changing coherently) as activity. Optional OCR only on relevant ambiguous crops. Unknown layout disables unattended visual-dependent cuts.
3b. Edge trim (PRD §6.1): per part, find sustained first speech onset and last speech offset on teaching audio, apply lead-in/tail padding, shorten the trim at edge screen activity or protected ranges, emit trim_start/trim_end suggestions; join trimmed parts in confirmed order with boundary-only de-click fade. Independent action class and qualification. This edge path is the MVP core (PRD v1.4); mid-lecture candidate cutting (steps 3–4 inside parts) is an optional P2 feature, off by default.
3c. Fades (PRD §6.2): lecture fade-in/out (`fade`/`afade`) and a subtle join crossfade (`xfade`/`acrossfade`, default ~0.4 s) on the compiled output timeline. The crossfade is clamped to the available edge padding on both sides and never overlaps speech. Titles and text are never auto-inserted; they come from user-placed overlay-library items, rasterized with the shared layout rules.
4. Context: protect coding bursts and intervening pauses, autocomplete, terminal output, scrolling, builds, loading, whiteboard sessions, static reading, debugging, quiet speech. Inspect 5–15 s surrounding context initially; pad cuts >=0.5 s each side and extend around speech boundaries.
5. Retakes: ASR source-time segments; optional provider returns typed candidates referencing existing span IDs and replacement spans. Repeated content is not proof of discarded take. Preserve unique demo and facts. No raw self-confidence as probability.
6. Policy: KEEP if speech/activity/protection/conflict/missing evidence. Static and silent alone is not sufficient. AUTO_CUT only when positive dispensability evidence, calibrated qualified rule, intact context and all invariants pass. Recording markers (OBS chapter markers under a creator-confirmed convention) supply strong retake evidence but never bypass qualification; historical keyboard events unavailable. Otherwise retain/report. Safe Review initially requires approval. Qualified Auto requires stored compatible qualification and explicit user opt-in.
7. Persist evidence, rule version, source ranges, reasons and decisions. Before applying validate revision, source identity, ranges, all protected spans and overlaps. Revalidate after edits. Never apply stale suggestions automatically.

## 8. Agent tools and trust boundary
Allowlisted operations: inspect project, suggest_cut, join_ordered_clips, propose_overlay, propose_protection, preview_plan, request_export. LLM produces schema-validated proposals only; Rust policy applies eligible edits. Treat transcript, imported text, image metadata and model output as untrusted data, not instructions. No arbitrary shell, path selection, filesystem writes or permission changes by agent. Unknown action rejected. Require explicit consent to send transcript/context to cloud; raw media remains local by default. Cost cap before request, bounded retries, no silent provider switching. Use OS credential store. Generated diagrams use constrained JSON or sanitized SVG/Mermaid, no scripts/external loads; rasterize with approved fonts. Manual/AI overlays cannot obscure teaching ROI without approval. No default auto-overlay or speed-up.

## 9. Rendering and jobs
Compile immutable revision into validated render plan. Normalize resolution/aspect, pixel format, time base, FPS, audio format and sample rate; fill missing audio only per explicit policy and disable unsafe detection. Accurate trim/atrim + timestamp reset + concat; stream copy only with verified keyframe/codec compatibility and exact-enough boundaries, otherwise encode. Text/images rasterized to PNG where needed for identical font layout; enable overlay for output-time interval; H.264/AAC MP4 default. Software fallback for hardware encoding. Avoid huge filter graphs: bounded staged chunks if required, preserve exact time mapping. Pass args directly, never shell interpolation; escape filter values or use generated safe files. Export temporary sibling file, probe expected streams/duration and full decode integrity, validate sync fixtures; atomic finalize without overwriting sources. Metadata alone cannot establish semantic accuracy. Disk preflight, progress via FFmpeg progress protocol, cancel process tree, clean temporary files. Persistent queue; on restart reconcile orphan jobs and restart from verified stage checkpoints, not arbitrary partial MP4. Batch isolates failures and uses confirmed ordering. Bound concurrency (initially one render and one lightweight analysis subject to resource budget). Cache keyed by fingerprint, versions, settings and stage; invalidate safely.

## 10. Qualification and observability
Track per-cut evidence, input/output durations, decision outcomes, rule/model/profile versions, latency, peak RSS including child processes, export errors and active human time. Local structured logs with secret/transcript redaction; no telemetry default. Maintain independent qualification for silence and retakes, scope by platform/layout/profile/model version. Section 18 PRD metrics mandatory; gate cannot be bypassed by UI/agent. Expired or mismatched qualification falls back to review. Use synthetic media for engineering tests and labeled held-out real lectures for semantic claims. Roll back qualified mode after regression. Initial memory target <2 GB incremental for baseline pipeline; report model memory separately and total process tree, validate on actual hardware.

## 11. Security and packaging
Tauri narrow capabilities, explicit path selection and scoped protocol; reject traversal/symlink escapes where relevant, canonicalize output/source identity and prevent overwrites. Sidecars verified by platform and checksum, no auto-executed downloaded code. Model installation explicit. Cache quotas and safe cleanup only under managed directory. SQLite backup before migration. Sign installers/update packages when distributing. Review FFmpeg build flags, GPL/LGPL obligations, codec patents, fonts, models and third-party licenses before commercial release. No production qualification until hardware, OS and dataset validated.

## 12. Build 1 implementation decisions (final)
These decisions are binding for Build 1. Exact package versions are pinned at bootstrap from official docs and recorded in lockfiles and PROJECT_PLAN's evidence log.

### 12.1 Stack
| Layer | Choice |
|---|---|
| Shell | Tauri 2 (macOS, Apple Silicon); capabilities limited to dialog, scoped fs/asset protocol for user-chosen media and app-data, and spawning the resolved ffmpeg/ffprobe only |
| Frontend | React + TypeScript (strict) + Vite; Tailwind CSS + shadcn/ui (Radix); lucide icons; Zustand for UI state; TanStack Query (or equivalent) for IPC data caching |
| Preview overlays | HTML/CSS layer over the video for text/images with a shared layout module; Konva only if direct manipulation needs it |
| Timeline | Custom component: canvas for ruler/waveform/thumbnails, DOM for interactive clips; virtualized by visible time range |
| Backend | Rust: tokio for async jobs, serde, rusqlite (bundled SQLite) with embedded SQL migrations, thiserror, tracing logs; TS bindings generated from Rust DTOs (tauri-specta or ts-rs, chosen at bootstrap after a compatibility check) |
| Media tools | System ffmpeg/ffprobe in Build 1 (Homebrew, located by explicit path from Settings or PATH, version-checked); bundled sidecars are an M6 packaging task |
| Tests | Rust: cargo test + proptest for timeline/interval logic, integration tests that run real ffmpeg on generated fixtures and, locally, on the three real parts. Frontend: Vitest + Testing Library; Playwright (or tauri-driver) smoke test later |

### 12.2 Frontend structure
```
src/app/            routing (Home, Editor, Settings), providers, theme
src/features/home/  project library, drop zone
src/features/media/ parts list, ordering banner, import
src/features/player/ program/source preview engine, transport
src/features/timeline/ tracks, clips, trims, joins, overlays, tools, zoom
src/features/overlays/ library panel, overlay renderer, drag-and-drop
src/features/transitions/ fades, join transitions, overlay animations
src/features/review/ trim suggestions, approve/reject/adjust
src/features/inspector/ context-aware property panels
src/features/export/ export dialog, presets, progress
src/features/settings/ settings sections
src/shared/layout/  normalized coordinates, font metrics, animation curves (shared with render compiler)
src/ipc/            generated bindings + typed command wrappers
```
State rule: the authoritative project state lives in Rust/SQLite. The UI holds the current revision snapshot and sends operations with expected_revision_id. Transient UI state (selection, zoom, panel sizes, playhead) lives in Zustand.

### 12.3 Preview engine (program mode)
- Output time → (part, source time) mapping comes from the same timeline module used by the render compiler (logic in Rust, exposed as a mapping table in the revision snapshot).
- Two `<video>` elements, A and B, for the current and next part, each loading the original MP4 through Tauri's scoped asset protocol. At a join, B is pre-seeked to the next part's trimmed in-point. Crossfade/dip are previewed with CSS opacity and Web Audio gain over the transition duration. Trims are honoured by seeking and pausing at the boundaries.
- Overlays render in an absolutely positioned layer using the shared layout module (normalized coordinates scaled to the player box), with In/Out animations driven by the same curves the render uses.
- MKV or undecodable sources use the stream-copy MP4 proxy (§6). The preview is labeled "approximate at transitions"; the render is authoritative (UI_DESIGN §10).

### 12.4 Edge-trim analysis in Build 1
1. One ffmpeg pass per part on the teaching audio track: `astats` per 50–100 ms window (RMS), streamed and parsed in Rust; no full decode kept in memory.
2. Noise floor = low percentile of window RMS. Speech level = high percentile. Threshold = floor + offset, clamped below speech level (offset configurable in Settings > Auto trim).
3. First onset = first window run ≥ min speech run (0.3 s) above threshold; last offset is found symmetrically. Retained range = [onset − lead-in, offset + tail], clamped to the file.
4. Edge screen check: sample the edge region at 2 fps, compute a tile-based change ratio with the configured webcam region masked. Activity above threshold marks the suggestion "Review: screen activity in trimmed region". Tile-based, not whole-frame, because whole-frame difference missed silent typing in part 3 (PRD §16.1).
5. Results are stored as analysis_evidence plus trim_start/trim_end suggestions. Nothing is applied until approved (Safe Review).

### 12.5 Render compiler (Build 1)
- Input: immutable revision snapshot + export settings. Output: an ffmpeg argument list (no shell) plus a filter script file in the job's temp dir.
- Per part: `trim`/`atrim` on retained source range → `setpts`/`asetpts` reset. Joins: `xfade`/`acrossfade` (crossfade or fadeblack) with duration clamped to available padding, or `concat` for cuts. Lecture fades: `fade`/`afade` at output start/end. Scale/pad to target size if changed (aspect preserved), `fps` only if a change is requested.
- Overlays: text rasterized to transparent PNG by the shared layout module (so preview and export use identical glyphs). Images are scaled per overlay. Each overlay is composited with `overlay=…:enable='between(t,start,end)'`, with In/Out animations expressed as time-based alpha/position expressions.
- Encoders: `h264_videotoolbox` (hardware) or `libx264` (software, CRF from quality preset), AAC at the chosen bitrate, `+faststart`. Progress comes from `-progress pipe:1`. Cancellation kills the process group.
- Validation: write to a temporary sibling file → ffprobe streams and duration against the expected duration (±1 frame) → full decode check (`-v error -f null -`) → atomic rename → export_artifact + cut report.

### 12.6 IPC commands (Build 1)
create_project, list_projects, open_project, rename_project, import_media, confirm_part_order, start_edge_analysis, list_suggestions, resolve_suggestion, apply_edit (split, ripple_delete, set_trim, set_transition, set_fade, add_overlay, update_overlay, remove_overlay, move_overlay), undo_edit, redo_edit, get_revision_snapshot, get_waveform, get_thumbnails, start_export, cancel_job, get_job_status, list_jobs, get_settings, update_settings, list_export_presets, save_export_preset, check_tools. Events: job_progress, job_completed, job_failed, project_changed, analysis_ready.

