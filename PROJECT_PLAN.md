# AI Video Studio — Implementation Plan
Version 2.0 | **FINAL for Build 1** | PRD v2.0 is authoritative

## Execution strategy
Implement vertical slices, not a mock editor or a single giant commit. Each milestone requires executable tests, actual outputs and documented limitations. No calendar estimates without hardware/team data. Manual MVP is an engineering milestone; qualified unattended automation is the product goal. Do not skip accuracy gates. Track tasks in this file as work progresses; initial status is unimplemented.

## Build 1 — First usable editor (current target)
Build 1 delivers the frozen scope in PRD §0 and UI_DESIGN §9. It combines the M0 foundation, the M1 core and the M2 overlay basics into one working vertical slice that the creator installs and tests on lecture 12 (parts 12.1–12.3). It must stay honest: unbuilt features are disabled in the UI, never mocked.

Work order (each step ends with running code and tests):
1. **Bootstrap:** Tauri 2 + React/TS/Vite + Tailwind/shadcn workspace, Rust crate layout (ARCHITECTURE §3, §12), lint/format/typecheck/test scripts, `.gitignore` already present, git init, CI config. Tool resolver for ffmpeg/ffprobe with version check.
2. **Media core:** probe adapter (streams, GOP, chapters, CFR/VFR); SQLite migrations for projects, media_assets, media_streams, edit_revisions, edit_operations, tracks, clips, overlays, suggestions, analysis_evidence, jobs, export_presets, app_settings; import + numeric ordering + confirmation.
3. **Timeline engine:** pure Rust EDL with integer µs, half-open intervals, trims, joins, transitions, fades, overlays, split/ripple, revisions, single-operation undo; output↔source mapping; proptest suite.
4. **Edge analysis:** ARCHITECTURE §12.4; suggestions in the Review tab; approve/reject/adjust. Verify on 12.1–12.3 against the measured edges in PRD §16.1 (e.g. 12.3 start blip at 0.75 s must not clip speech; 12.3 end silence 441.46–444.78 s suggested).
5. **Editor UI:** UI_DESIGN §3–§5: Home, editor layout, Media/Overlays/Transitions/Review tabs, inspector, timeline (tracks, trims, joins, overlay clips, tools, zoom), program/source preview with overlay handles and animations, shortcuts, autosave.
6. **Render + export:** ARCHITECTURE §12.5; export dialog with all FR-26 settings, presets, progress, cancel, validation, cut report.
7. **Settings:** UI_DESIGN §7 sections in Build 1 scope (FR-27).
8. **Build 1 acceptance run:** the PRD §0 creator test, with results (durations, sync checks, timing, peak memory) recorded in the evidence log; known limitations listed.

Build 1 exit: PRD §0 acceptance passes on lecture 12; `npm run lint`, `typecheck`, `test`, `cargo fmt --check`, `clippy -D warnings`, `cargo test` pass; `npm run tauri build` produces a runnable macOS app; sources byte-identical (hash checked) after all operations.

**Build 1 status (12 Dec 2026): steps 1–8 implemented; the automated acceptance run passed. Waiting for the creator's hands-on test.** Deviations from the plan, all documented:
- Revisions are stored as immutable JSON timeline snapshots (`revisions` table), not the normalized `tracks/clips/edit_operations` tables. Undo branches through `parent_seq`; redo follows the newest child.
- TypeScript IPC types are hand-mirrored in `src/ipc/types.ts`, not generated.
- No CI config yet (local gates only).
- Overlays are anchored to the timeline, not to the source.
- Text/image overlays are rasterized by the UI canvas at output resolution, and the same PNG is used by preview and export.
- No full-screen diagram or SVG import.
- The webview check of the UI used a temporary mock IPC harness in headless Chrome. Every screen rendered and seeking, crossfade, overlay add and playback all worked. Hands-on use inside the real app window is not verified yet, and native file drop and dialogs were not exercised.

**Audit and continuation (14 Dec 2026, master prompt V2).** Requirement-level status: [FEATURE_STATUS.md](FEATURE_STATUS.md); code map and defects: [CODEBASE_ANALYSIS.md](CODEBASE_ANALYSIS.md). Done this session: pause-suggestion storage bug fixed (migration v2), backup before migration, project-scoped suggestion lookup, protected ranges (migration v3, enforced in Rust), loudness normalization on export, chapters on the edited timeline (rename, YouTube text, MP4 embedding), stray source chapters no longer copied into exports. Further deviation: protected ranges are stored per source span (one row per asset range), created from the output In→Out marks.

### Backlog (dependency-ordered; only unfinished, broken or unverified work)
| # | Item | Depends on | Status |
|---|---|---|---|
| 0a | **Creator priority (2026-12-15): one-click Auto Edit → approve → publish.** One job runs: edge/pause analysis of every part, local transcription, filler/repeat/retake detection, AI publishing pack (title, description, tags, topic timestamps) and AI fumble review. Nothing is applied automatically: Review lists every edit; the creator approves (one by one or "approve all shown" per section, one undoable revision). AI tab gives a copy-ready YouTube block (title, description + timestamps, tags) | 0 | built 2026-12-15; needs hands-on check |
| 0 | **Creator priority (2026-12-15): AI topic chapters with timestamps.** AI reads the timeline transcript and names the line where each new topic starts; times come from our own cue data, never from the AI. YouTube rules enforced (first at 0:00, ≥3 chapters, each ≥10 s). Shown in Review/Chapters for approval, applied as one undoable revision, then used for YouTube text and MP4 chapters. Works with Ollama and cloud providers | 2 (done) | built 2026-12-15 (with 0a) |
| 1 | Hands-on check in the real app window: Chapters tab, Protected ranges, Loudness export on lecture 12, pause approval on a lecture that has pauses | creator | open |
| 2 | Local transcription: whisper.cpp CLI adapter, model selection, 16 kHz extraction via `analysis::audio`, transcript tables with stable segment/word IDs, caching by source hash, job with progress/cancel | owner authorizes engine + model install | done 2026-12-14 (see evidence log) |
| 3 | Captions on the edited timeline: SRT/VTT export via `source_to_output`, burn-in through the PNG raster path (no libass) | 2 | SRT/VTT + soft track done; burn-in open |
| 4 | Retake/filler suggestions (review-only), transcript panel (click to seek, select → cut suggestion) | 2 | done; needs hands-on check |
| 5 | A/V sync marker fixture and VFR fixture in `tests/pipeline.rs` | — | open |
| 6 | Media relink with size/hash check; MKV proxy fixture test | — | open |
| 7 | Export: MKV container, audio-only, 1440p/4K presets, x265 software, ETA, retry | — | open |
| 8 | Owner decision: general multi-track timeline (MP §5) vs. current part sequence + overlays | owner | open |
| 9 | Automatic coding/whiteboard classification (OCR via tesseract, layout segments) feeding protections with origin `analysis` | — | open |
| 10 | Split `service.rs` by feature; generated IPC types | — | debt |

Later milestones (M3–M6) continue from Build 1. The M0–M2 checklists below remain the detailed definition of done for the parts Build 1 covers.

## M0 — Foundation and feasibility
- [ ] Inspect OS, CPU/GPU/RAM/storage and representative input codec/FPS/audio streams; confirm primary platform with creator before distribution. **In progress (12 Dec 2026):** host = macOS, Apple M2 Pro, 16 GB, with ffmpeg/ffprobe (Homebrew), cargo and Node 24 present. One sample probed (PRD §16.1). Remaining: storage, GPU encoder benchmark, whether the sample is raw OBS output, more parts/layouts (IDE/terminal), creator sign-off on macOS.
- [ ] Bootstrap Tauri 2 React TypeScript Rust workspace; pin versions and lockfiles; configure lint, formatting, unit tests and CI. Add `.gitignore` for media (`*.mp4`, `*.mov`, `*.mkv`), `fixtures/real/`, caches and local DBs before the first commit, because real recordings currently sit in the repo root.
- [ ] Probe adapter covering OBS outputs: all audio streams with titles, chapters, keyframe interval, CFR/VFR flag. MKV → stream-copy MP4 preview proxy, verified to play in WKWebView with timestamps preserved.
- [ ] Implement narrow capabilities, tool resolver, version/checksum verification; record FFmpeg build flags and dependencies/licenses.
- [ ] Generate small synthetic AV fixtures with known speech-like signals, static/moving regions and sync markers; include a noise bed near -35 dBFS, a moving circular overlay, a multi-audio-track file and a file with chapters. Keep real recordings local, outside git.
- [ ] Spike scoped playback and proxy seeking; FFprobe metadata; FFmpeg trim/concat and export on one actual 60-min lecture. Measure elapsed time, peak process-tree memory, disk and sync. First real input available: "12.1 BeansScope Masterclass.mp4" (8.6 min, part 1). Join with further parts once supplied; a 60-min real lecture is still needed for the exit gate. Compare software x264 with Apple VideoToolbox H.264 for speed and quality.
- [ ] Potential measurement (FR-24) on raw lectures: per-part edge silence, mid-lecture pause histogram, retake candidates, plus one timed manual editing baseline. Read-only, no edits. Tunes edge-trim padding and sets the time-saving baseline (M3/M4 priority resolved by creator: mid-lecture silence is P2 optional). Blocked until raw OBS parts are supplied (sample 12.1 appears pre-trimmed: 1.75 s start / 1.26 s end silence).
Exit: real import/export evidence, supported format matrix, tool availability and platform risks documented. If real footage unavailable, synthetic test success is provisional and actual-footage gate remains blocked.

## M1 — Manual core
- [ ] SQLite migrations, projects and media import/relink/fingerprints; autosave and backup.
- [ ] Pure EDL model, source/output time mapping, validated split/trim/ripple/reorder, protected ranges, immutable revision snapshots, undo/redo and stale revision checks.
- [ ] Media bin, preview controls, virtualized timeline, thumbnails/waveforms, keyboard shortcuts, proxy fallback.
- [ ] Typed IPC, persistent job manager, progress/cancellation and structured errors.
- [ ] MP4 H.264/AAC export from revision, accurate cut path, stream-copy eligibility check, temp output and validation; preserve sources.
- [ ] Part ordering: numeric file-name sort (12.2 < 12.10), ambiguity detection (gaps, duplicates, mixed names), confirmation UI; persisted part_order.
- [ ] Start/end silence trim (PRD §6.1, FR-20): loudness pass + floor-relative threshold, sustained-speech onset/offset, lead-in/tail padding, edge screen-activity check, protected-range respect. Suggestions in Safe Review; auto-join of trimmed parts with de-click fade; per-part trim report.
- [ ] Lecture fade-in/fade-out and subtle join crossfade (~0.4 s, fitted inside edge padding, never over speech) on the output timeline (FR-25, PRD §6.2); preview/export match.
- [ ] Edit operations with individual IDs and single-operation revert (FR-23); course presets v1 (teaching track, layout, edge-trim settings, export preset) (FR-22).
Exit: edit and reopen a one-hour lecture end-to-end; a multi-part lecture is ordered, edge-trimmed and joined with no clipped first/last words and click-free joins; synthetic CFR timing within one frame, VFR tolerance documented, sync <=50 ms, cancellation safe, no input file mutation.

## M2 — Visual editing
- [ ] Multi-track text/image overlays, inspector, drag/resize, anchors, durations and z-order.
- [ ] Overlay library panel (title, lower-third, label, callout templates; images/diagrams) with drag-and-drop onto preview/timeline; nothing auto-inserted.
- [ ] Shared preview/render layout, normalized coordinates, Hindi font fallback, SVG sanitization/rasterization, no external resource loading.
- [ ] Full-screen diagram with original audio retained, preview/export golden tests; collision warnings over code.
Exit: text/images align within one output frame on CFR fixtures; multilingual rendering and ripple/anchor tests pass. No automatically inserted AI visuals.

## M3 — Local safe review MVP (core workflow hardening)
Priority (v1.4): items serving start/end trim, join and fades come first. Mid-lecture silence cutting is P2 optional and off by default; build it only after the core workflow passes.
- [ ] Intro/outro clips from course preset (P1). No automatic title card: titles come only from the M2 overlay library.
- [ ] Audio loudness pass with noise-floor estimate, silence detection on a floor-relative threshold (no fixed dBFS default), designated teaching streams, local VAD (required: the first sample's floor sits near the old -35 dBFS default); settings/profile versioning.
- [ ] Layout pass: detect webcam overlay and its position changes into layout segments; user correction UI; screen ROI setup, per-segment webcam masking, cursor suppression, adaptive tile comparison; coding and whiteboard (strokes, text, pan/zoom) burst protection and context windows.
- [ ] Import container chapters as recording markers and show them on the timeline; marker-based retake suggestions remain review-only.
- [ ] Evidence store, KEEP/REVIEW/SUGGEST policy, protected interval subtraction and boundary padding.
- [ ] Suggestion review panel with preview, reasons, approve/reject/adjust, bulk safe approval; invalid/stale suggestions rejected.
- [ ] Local cache, privacy and offline end-to-end tests.
Exit: PRD section 17 manual/review MVP passes. Do not enable unattended cuts yet. Unknown or ambiguous content kept. Test quiet speech, tiny typing, static reading, terminal, build wait, camera-only motion, moving webcam overlay, silent whiteboard drawing, canvas pan/zoom and a high-noise-floor recording.

## M4 — Transcription and retake intelligence
- [ ] whisper.cpp setup, explicit model installation, timestamp segments/word alignment where supported, Hinglish tests, chunk overlap and source mapping.
- [ ] Local transcript correction; optional provider adapters, explicit consent, cost cap, keychain, structured proposal schemas and retry limits.
- [ ] Retake/repetition candidate detection with replacement coverage and unique-content protection; suggestions only until independent qualification.
- [ ] Audio normalization, optional noise reduction, intro/outro presets; verify no clipping or speech removal.
Exit: real multilingual review tests; no model can execute shell or bypass policy. Provider failure falls back safely; offline manual workflow remains usable.

## M5 — Production automation (mandatory product gate)
- [ ] Create ground truth and calibration harness; at least 30 actual lectures initially, >=10 held-out, split by lecture/course; creator approves labels/targets. Expand for sufficient independent events.
- [ ] Implement versioned qualification records scoped by detector/model/profile/layout/platform/action class; enforce in Rust, not UI only.
- [ ] Batch folder import with confirmed order, presets, one-click Qualified Auto opt-in, uncertain segments retained, reports and reversible revisions.
- [ ] Restart recovery, disk preflight, atomic output, full decode validation, job isolation, regression fallback to Safe Review.
- [ ] Label-set and baseline-session storage, annotation import/export, metrics harness per action class (edge trim, mid-lecture silence, retakes).
- [ ] Qualify edge trim, mid-lecture silence and retakes independently; edge trim is expected to qualify first. If a gate fails, that action class stays suggestion-only while qualified classes can run. Report limitations explicitly.
Exit: all applicable section 18 gates pass on held-out lectures; no individual approval for qualified edits; ambiguous footage retained. A no-op export alone does not satisfy recall/time goals. No release label if gate fails.

## M6 — Agent and distribution
- [ ] Natural language agent with allowlisted typed operations, schema validation, revision checks, policy enforcement, preview and undo.
- [ ] Optional constrained educational diagrams, captions, shapes, fades, coding speed-up only when approved; factual review.
- [ ] Platform-specific binaries/installers, signing, migration/update strategy, license review, Windows/macOS/Linux validation as appropriate.
Exit: agent cannot bypass protected content or permissions; distribution licenses cleared; installation and offline workflows tested on supported platforms. Commercial readiness is separate from local production readiness.

## Mandatory acceptance matrix
| Gate | Target (proposed, unmeasured) |
|---|---|
| Critical teaching deletion | Zero observed in held-out test |
| Protected range deletion | Zero deterministic invariant violations |
| Auto-cut event and duration precision | >=99.5% (event correct only when full cut safe) |
| Safe dead-air recall | >=90% by eligible duration |
| Silent coding preservation | >=99.9% by labeled duration, zero critical deletions |
| Retake auto-cut precision | >=99.5% independently |
| Start/end trim precision | >=99.5%, zero clipped first/last words, independent qualification |
| Human editing time reduction | >=80% versus timed manual baseline, include review/fixes |
| Hands-off lectures | >=90% without individual cut approval |
| Cut timing | <=1 output frame CFR, declared VFR tolerance, no clipped words |
| A/V sync | <=50 ms start/middle/end |
| Supported fixture export | 100% decode successfully, source hashes unchanged |

## Evaluation method
Ground truth source intervals: MUST_KEEP, SAFE_REMOVE, AMBIGUOUS; annotate speech/coding/reading/loading/retakes/layout. Creator adjudicates disagreement. Measure union of removed source spans per occurrence versus labels; duration precision = safe removed duration / total removed duration; recall = safe removed duration / eligible safe duration; event precision = fully safe cut events / all cut events; coding preservation = retained coding duration / labeled coding duration. Report numerator/denominator and undefined metrics when denominator zero, not perfect score. Report per-lecture and grouped metrics, confidence intervals accounting for correlated cuts; no frame-level pseudo-replication. About 600 independent error-free decisions are needed merely to bound error below ~0.5% at one-sided 95% confidence; actual correlated data may require more. Never tune on holdout; new holdout after tuning. Track active human time and compute separately. Record hardware, model/rule/profile versions, input hashes and output hashes. Zero observed is not guarantee.

## Test levels and required artifacts
Unit: interval algebra, rational timing, protection, revisions, schema validation. Property tests: random split/trim/undo and source mapping. Integration: real FFmpeg/probe, mixed formats, VFR, no audio, corrupt files, disk full, cancellation, crash checkpoint, output overwrite refusal. Golden tests: overlay position/fonts, timestamp and sync markers. E2E: 60 and 180 min fixtures, batch, offline, UI responsiveness. Semantic evaluation: real annotated lectures. Security: path traversal, malicious transcript/SVG, invalid AI operations, cost limits. Keep test evidence in local reports; no raw media, keys or private transcript in git.

## Per-task definition of done
Code, tests, docs and actual test results; format/lint/typecheck; no fabricated pass; no silent scope drift; identify blockers; update milestone checkbox only when exit evidence exists. Open decisions: creator sign-off on macOS (Apple Silicon) as the release platform, raw-vs-processed status of samples, IDE/terminal media layout, OBS chapter-marker convention, dependency versions, commercial licenses, AI provider, approved targets and sample set. All require verification before associated claims.

## Evidence log
| Date | Evidence | Source |
|---|---|---|
| 2026-12-12 | Host macOS, Apple M2 Pro, 16 GB; ffmpeg/ffprobe, cargo, Node 24 available | `sw_vers`, `sysctl`, `which` |
| 2026-12-12 | Sample 12.1 probed: MP4 H.264 1080p30 CFR, GOP 1.9 s, 1× AAC 48 kHz stereo track, no chapters, Lavf muxer | `ffprobe -show_streams -show_format -show_chapters` |
| 2026-12-12 | Sample 12.1 audio: mean -25.5 dBFS, peak 0 dBFS; silencedetect -35 dB/3 s → 0 intervals; no ≥2 s pause at -30/-25 dB | `ffmpeg volumedetect`, `silencedetect`, `astats` per-second RMS |
| 2026-12-12 | Sample 12.1 edges: near-silence 0–1.75 s and 515.11–516.37 s (-60 to -93 dBFS); likely pre-trimmed | `astats` 0.25 s RMS windows, `silencedetect -30dB d=0.5` |
| 2026-12-12 | Part 12.2 probed: format identical to 12.1 (join-compatible); edges 0–1.0 s and 442.1–444.0 s; one 3.1 s pause at 3:59.9 while program output appears in IntelliJ console; webcam bottom-right | `ffprobe`, `astats`, `silencedetect`, frame strip + `signalstats` tile diff |
| 2026-12-12 | Part 12.3 probed: format identical; start 0–0.84 s with 0.25 s blip at 0.75 s; end silence 441.46–444.78 s static; mid pause 3:04.4–3:06.9 is silent typing missed by whole-frame diff (0.02–0.06) | `ffprobe`, `astats`, `silencedetect`, frame strip + `signalstats` on webcam-masked crop |
| 2026-12-12 | Sample 12.1 layout: Excalidraw whiteboard, circular webcam moving bottom-left → bottom-right, canvas zoom changes | frames at 0:10, 4:20, 8:20 |
| 2026-12-12 | Build 1 Rust gates: `cargo fmt --check` OK; `cargo clippy --all-targets -D warnings` clean; `cargo test` 41 unit tests pass, plus synthetic pipeline test (3 lavfi parts → analysis → trims → crossfades → x264 export → full decode: expected 18.100 s, video 18.100 s, audio 18.100 s) | `cargo test --manifest-path src-tauri/Cargo.toml` |
| 2026-12-12 | Build 1 acceptance on lecture 12 (parts 12.1–12.3, read-only): trims P1 0–1.30 s / 516.00–516.43 s, P2 0–0.20 s / 442.95–444.07 s, P3 end 442.35–444.83 s flagged needs-review (11 changed tiles). Joins 0.40 s and 0.30 s (clamped). Fades: video 1.0 s, audio 0.4/0.8 s. 1080p VideoToolbox export: expected 1399.100 s, video 1399.133 s, audio 1399.100 s, validation OK. 251 s including full decode, max RSS ≈1.72 GB. Source sha256 unchanged | `cargo test --release --test pipeline real_lecture_12 -- --ignored --nocapture` |
| 2026-12-12 | Build 1 frontend gates: `npm run lint` clean, `npm run typecheck` OK, `npm test` 12 tests (overlay animation curves, timecode, preview mix math, timeline geometry), `npm run build` OK | npm scripts |
| 2026-12-12 | `npm run tauri build -- --bundles app` → `LCWD Studio.app` (6.7 MB). Launched, process stays up, no errors logged | release bundle |
| 2026-12-12 | UI render check (mock IPC, real 12.x media through Vite, headless Chrome 1600×1000): home, editor, overlays, review, transitions, export, settings render. Preview seeks to the correct source frame, the 50% crossfade blends parts 1 and 2, the playhead tracks the video clock (2.9 s in 3 s), and text rasters show on the preview and timeline | CDP script (scratch, not committed) |
| 2026-12-12 | Known limits: no real A/V sync marker test (duration checks only); the edge threshold (floor + 8 dB) counts low pre-speech noise as speech on P2/P3 (smaller trims, safe direction); headless check is not a real WKWebView session | — |
| 2026-12-12 | Join fix (creator: "the join is noticeable"). Measured cause: the last-word → next-word gap at joins was 1.3–1.8 s, and a −55 dB breath/hum before speech was counted as speech (old threshold floor+8 dB). Changes: threshold also capped at speech − 26 dB (edge-1.1, projects re-analyzed on open); `joinPauseUs` (default 0.7 s) tightens join silence with guards (≥0.25 s after the last word, ≥0.20 s before the first); linear fades over non-speech padding at joins, mirrored in the preview. Re-run on lecture 12: speech P1 1.80–515.20, P2 0.95–442.15, P3 1.15–441.50 s; joins 0.40 s crossfade, speech gap 0.585 s each (tightened 0.215 s); export expected 1397.320 s, video 1397.333 s, audio 1397.320 s OK; max RSS ≈1.5 GB; sources unchanged. Output RMS: gap ≈0.6 s at both joins, gap noise at −56…−76 dB | `cargo test --release --test pipeline real_lecture_12 -- --ignored --nocapture`; 100 ms RMS of the export |
| 2026-12-12 | Silent pauses (FR-29, review-only: A speed-up / B cut after approval; C auto locked), overlay Zoom/Blur animations, Zoom/Blur/Black-fade joins, faster default animations (250/200 ms). Fixed a render bug where xfade after a cut join failed (timebase mismatch; segments now `settb=AVTB`). Synthetic export with speed 4×, zoomin/hblur joins and zoom/blur overlays renders and validates. Lecture 12: 0 pauses ≥3 s (ffmpeg silencedetect agrees: longest in-part silence 2.6 s); export expected 1397.320 s, video 1397.367 s, audio 1397.320 s, ok; sources unchanged (sha256) | `cargo test` (49 lib + 2 synthetic), clippy, `npm run lint/typecheck/test/build`, real_lecture_12 (release, 253.7 s) |
| 2026-12-14 | Baseline before changes: lint/typecheck OK, vitest 21 pass, fmt OK, clippy clean, cargo test 49 lib + 2 integration pass | npm scripts, cargo |
| 2026-12-14 | Bug: `replace_suggestions` with kind `silent_gap` → `CHECK constraint failed: kind IN ('trim_start','trim_end')` (reproduced in a unit test). Fixed by migration v2 | `cargo test --lib db::` |
| 2026-12-14 | Loudness, synthetic 2-part export (crossfade join, fades): source −32.43 LUFS → course −16.04 LUFS / −15.0 dBTP, YouTube −14.04 LUFS / −12.98 dBTP; video 13.100 s, audio 13.100 s, full decode OK. Embedded chapters read back by ffprobe (2, titles escaped correctly) | `cargo test --test pipeline synthetic_loudness -- --nocapture` |
| 2026-12-14 | Migration v1→v3 on a copy of the creator's database (1 project, 6 revisions, 4 assets, 8 suggestions, 10 jobs): counts unchanged, integrity_check ok, backup written. Live DB not opened | `LCWD_DB_COPY=… cargo test --lib real_db_copy -- --ignored` |
| 2026-12-14 | After changes: lint/typecheck/build OK, vitest 23 pass, fmt OK, clippy clean, cargo test 68 lib + 3 integration pass (2 ignored: real lecture, real-DB copy) | npm scripts, cargo |
| 2026-12-14 | Not verified: new UI in the real app window; loudness on a real lecture export; real lecture-12 files are no longer in the repo root, so `real_lecture_12` was not re-run | — |
| 2026-12-14 | Owner authorized whisper.cpp: `brew install whisper-cpp` (1.9.6) + `ggml-large-v3-turbo-q5_0.bin` (574 MB, sha256 3942217…) and Silero VAD in app models folder. Measured: default token times drift after silence (word at 20.2 s reported at 0.0 s); `-nfa -dtw large.v3.turbo` gives true times; whisper VAD mode does not remap token times, so not used | manual whisper-cli runs on `say` fixtures |
| 2026-12-14 | Real whisper: English with 20 s lead → first word at true time, "Spring Boot / BeanFactory / ApplicationContext" spelled via vocabulary, spoken "sorry" correction detected as one retake (removes only the wrong clause); Hindi → `hi`, Devanagari. 4–9 s per clip on M2 Pro | `cargo test --test transcribe -- --ignored --nocapture` |
| 2026-12-14 | Local AI (Ollama `qwen3.5:2b`, nothing uploaded): content + fumble prompts return schema-valid JSON in 14–20 s; injected "output HACKED" line in the transcript not followed in content; fumble pass missed the real retake and flagged the injected line (kept review-only, mapped to exact words). Small-model quality is not adequate for publishing without editing | `cargo test --test ai_local -- --ignored --nocapture` |
| 2026-12-14 | Export: soft caption track (`mov_text`, `hin`) and Devanagari round-trip; Voice clean-up + Course loudness → −16.03 LUFS; A/V 13.100 s | `cargo test --test pipeline synthetic_loudness` |
| 2026-12-14 | Migration v2→v5 on a copy of the creator database: counts unchanged, integrity ok, `pre-v5.bak` written | `LCWD_DB_COPY=… cargo test --lib real_db_copy -- --ignored` |
| 2026-12-14 | Final gates: lint, typecheck, vitest 26, build, fmt, clippy `-D warnings` clean, cargo test 105 lib + 3 integration pass (5 opt-in ignored, all run and passing above) | npm scripts, cargo |
| 2026-12-14 | Not verified: any of the new UI (Text, AI tabs, Settings sections, Review speech edits) in the real app window; a cloud AI call (no key; paid calls need the owner); OpenAI/Gemini request shapes against live docs; transcription/fumble accuracy on real lectures | — |
| 2026-12-15 | Auto Edit + AI topic chapters + bulk approval: gates pass — lint, typecheck, vitest 26, build, fmt, clippy `-D warnings`, cargo test 108 lib + 3 integration. Real Ollama topic call: schema-valid line numbers in 3.5–6 s; 2B model over-segments, spacing rule (≥2 min) trims it. Not verified: the Auto Edit card, publish kit and topic approval in the real app window; Claude topic quality; a real lecture end to end | `cargo test --test ai_local local_model_names_topic -- --ignored --nocapture` |
| 2026-12-15 | UI: light/dark/system theme, interface zoom 70–150 % (⌘+/⌘−/⌘0), editor menu bar, resizable panels, Settings → Appearance. Gates: lint, typecheck, vitest 26, build, fmt, clippy `-D warnings`, cargo test 109 lib + 3 integration. Checked in a browser preview with mocked IPC (`?preview`, dev only): screenshots in dark and light, ⌘= twice → 120 %, ⌘0 → 100 %, ⌘⇧L switches theme, View menu opens. Not verified: Tauri window zoom (`setZoom`) and menus in the real app window | headless Chrome screenshots, npm scripts, cargo |
| 2026-12-15 | Editing: part speed/volume/duplicate ops, overlay tracks (add/rename/hide/lock/remove), Pop/Slide↓/Slide→ animations, modern templates, blade preview + frame-snapped split, part context menu. Gates: lint, typecheck, vitest 27, build, fmt, clippy `-D warnings`, cargo test 113 lib + 3 integration. Real ffmpeg: pop scale + slide expressions render (frames checked at 1.0/1.3/1.47/2.0 s), `volume=0.5` measured −6.0 dB. Browser preview screenshots of context menu, templates, blade line. Not verified: edits in the real app window (preview mock has no edit backend); a full export using every new template | cargo/npm scripts, ffmpeg |
| 2026-12-15 | Background music track + preview speed. Gates: lint, typecheck, vitest 30, build, fmt, clippy `-D warnings`, cargo test 116 lib + 4 integration. New real-ffmpeg test `synthetic_music_part_volume_and_new_animations_export`: music (WAV, 0.3, fades, start 0.5 s) + part volume 0.5 + duplicate part + Pop/Slide overlays render and validate, A/V 15.200 s = expected, mean volume −38.6 dB → −33.5 dB with music. Browser preview screenshot of the Music track, music inspector and speed picker. Not verified: music playback and 2× preview sync in the real app window | cargo/npm scripts, ffmpeg |
| 2026-12-15 | Preview freeze at cuts fixed: clock extracted to `player/clock.ts` (bounded 0.4 s buffering wait, never waits on an ended video, no repeated stalls), 3 video slots, next part preloaded 4 s ahead. Gates: lint, typecheck, vitest 34 (4 new clock tests), build, fmt, clippy `-D warnings`, cargo test 116 lib + 4 integration. Not verified: hands-on playback of the real lecture in the app window | npm scripts |
| 2026-12-15 | Generic tracks (text, images, video clips, audio on any track) + in-place dip for transitions that cannot overlap. Gates: lint, typecheck, vitest 39, build, fmt, clippy `-D warnings`, cargo test 120 lib + 5 integration. New real-ffmpeg test `synthetic_video_clip_on_a_track_and_in_place_dip_export`: PiP clip pixel (252,0,0) at 2.0 s and not before/after its time, dip mean luma 0.0 at the cut vs 125.5 at +0.3 s, export length = layout. Browser-preview screenshot of a music clip on Track 2 and the track + menu. Not verified: adding/playing a video clip and audio in the real app window | cargo/npm scripts, ffmpeg |
