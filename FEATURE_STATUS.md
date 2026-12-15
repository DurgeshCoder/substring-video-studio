# Feature Status Matrix

Audit date: 2026-12-14 · Base revision: `2d08457` (master) plus the uncommitted work listed in CHANGELOG.md "Unreleased".
Requirement source: `AI_VIDEO_EDITOR_MASTER_PROMPT_V2.md` (MP §n). Project contract: PRD.md, AGENTS.md (AGENTS rules override MP where stricter, e.g. review-only cuts until qualification).

Statuses: **VC** verified complete · **IU** implemented, unverified · **PI** partially implemented · **BR** broken · **NI** not implemented · **BL** blocked · **NA** not applicable. "Verified" means an automated test or a recorded run exercised it; UI behaviour inside the real app window has **not** been hands-on verified in any session (see PROJECT_PLAN evidence log).

Priority: P0 safety/correctness · P1 core lecture workflow · P2 important editor capability · P3 later/optional.

## Verification baseline (2026-12-14)
| Command | Before this session | After this session |
|---|---|---|
| `npm run lint` | pass | pass |
| `npm run typecheck` | pass | pass |
| `npm test` | 21 tests pass | 26 tests pass |
| `npm run build` | — | pass (pre-existing chunk-size warning) |
| `cargo fmt --check` | pass | pass |
| `cargo clippy --all-targets -D warnings` | pass | pass |
| `cargo test` | 49 lib + 2 integration pass, 1 ignored | 105 lib + 3 integration pass; 5 opt-in (`--ignored`) |
| Opt-in real engines | — | whisper.cpp en/hi (2 pass, ~8–12 s), local Ollama AI (1 pass, ~14–20 s) |
| Real DB migration (copy of creator DB) | — | pass: v2→v5, counts unchanged, integrity ok, backup written |

## §5 Core editing
| ID | Capability | Status | Evidence | Action / acceptance | Pri |
|---|---|---|---|---|---|
| MED-01 | Import multiple video files (mp4/mov/mkv/m4v), numeric part ordering + confirmation | VC | `service::import_media`, `ordering.rs` tests, lecture-12 run | Preserve | — |
| MED-02 | Audio clips (music, sounds: MP3/M4A/WAV/FLAC/OGG/AIFF) on any track: add from File menu, a track's + menu or ⌘⇧M (lands on a free track), move along and between tracks, trim, volume, fades, mute, remove; mixed under the normalized lecture audio, follows the lecture fades; hidden tracks are silent in preview and export | IU | `MusicClip.track`, `ops.rs` `validate_music`, compile test `music_is_placed_faded_and_mixed_under_the_lecture`, real-ffmpeg `synthetic_music_part_volume_and_new_animations_export` | Loop / auto-ducking not built; hands-on check in the app window | P1 |
| MED-03 | Import images | PI | image overlays only (`Overlay.image_path`), not a media-bin asset | Extend media bin | P3 |
| MED-04 | Import subtitle files | NI | — | Needs transcript model (TRN-*) first | P2 |
| MED-05 | Drag-and-drop import | IU | `Home.tsx` drop zone; native drop not exercised in real window | Hands-on check | P2 |
| MED-06 | Thumbnails (filmstrip) | VC | `media/thumbs.rs`, lecture-12 run | Preserve | — |
| MED-07 | FFprobe metadata (streams, VFR flag, GOP, chapters) | VC | `media/probe.rs` tests | Preserve | — |
| MED-08 | Search/filter media | NI | — | Low value for 3–20 parts | P3 |
| MED-09 | Missing media detection | PI | `AssetRow.missing` shown; analysis/export refuse | Relink NI → add `relink_media` with fingerprint check | P2 |
| MED-10 | Proxy generation (stream-copy MP4 for MKV) | IU | `thumbs::make_preview_proxy`; no MKV fixture test | Add MKV fixture test | P2 |
| TL-01 | Primary video track with parts, overlay tracks, audio waveform row | VC | timeline components; layout tests | Preserve | — |
| TL-02 | Multiple video/audio/text/subtitle tracks (general NLE) | NI | single primary A/V track by design (Build 1) | Architectural decision needed before adding (see CODEBASE_ANALYSIS §6) | P2 |
| TL-03 | Zoom, scroll, playhead, frame step, scrub, snapping, in/out | IU | `Timeline.tsx`, `shortcuts.ts` tests; headless check only | Hands-on check | P2 |
| TL-04 | Markers (user) | NI | — | Could reuse chapter keys | P3 |
| TL-05 | Generic tracks above the lecture: each holds any mix of text, images, video clips and audio. Add, rename, hide (left out of preview + export, audio included), lock, remove empty (max 12); items drag between tracks. The lecture (V1) stays its own track. Mute/solo/reorder of tracks not built | IU | `Op::SetTracks/RemoveTrack` (ops test `any_track_holds_video_clips_and_audio_and_keeps_them_on_removal`), `OverlayTracks.tsx`, `freeTrack` (`clip.test.ts`) | Hands-on check in the app window | P1 |
| TL-06 | Ripple delete, split, trim, reorder parts | VC | `timeline/ops.rs` unit + proptest | Preserve | — |
| TL-07 | Undo/redo with branching revisions | VC | `db.rs` revisions test, service test | Preserve | — |
| TL-08 | Responsive with thousands of ops | IU | filmstrip virtualized to viewport; no perf measurement | Profile a 3 h project | P2 |
| ED-01 | Copy/paste/duplicate overlays | IU | `editor/commands.ts` | Hands-on check | P3 |
| ED-02 | Part editing: right-click menu (split here, duplicate, move earlier/later, speed 1–4×, mute / volume 0–200 %, delete), Clip section in Properties, ⌘D duplicates a part | IU | `Op::SetPartSpeed/SetPartVolume/DuplicatePart` (ops tests), `volume=` in export (compile test; ffmpeg −6.0 dB at 50 % measured), `ContextMenu.tsx`, `Inspector.tsx` | Preview caps volume at 100 %; hands-on check | P1 |
| PLY-02 | Smooth preview across cuts: bounded buffering wait (≤0.4 s), never stalls on an ended video, 3 video slots with next-part preload 4 s ahead | IU | `player/clock.ts` (+ `clock.test.ts`), `Preview.tsx` | Hands-on check on the real 3-part lecture in the app window | P0 |
| PLY-03 | Transitions at cuts with speech on both sides (splits, mid-lecture cuts, sped parts): instead of silently becoming a hard cut, they play as a quick in-place dip through black (≤0.2 s each side); no overlap, no time removed, audio untouched; identical in preview and export | IU | `JoinLayout.flash_us` (layout test), compile test `transition_without_room_renders_as_in_place_dip`, `mix.test.ts`, real-ffmpeg frame check (black at the cut) | Zoom/blur keep their look only where padding allows an overlap | P1 |
| ED-04 | Preview speed 1× / 1.25× / 1.5× / 2× (transport, View menu, Shift+. / Shift+,): review and edit faster; export unchanged | IU | `stores/editor.ts` previewRate, `Preview.tsx`, `MusicPlayer.tsx`, `Transport.tsx` | Hands-on check of A/V sync at 2× in the app window | P1 |
| ED-03 | Smoother split: blade hover line with frame timecode, splits snap to frame starts, right piece selected after split; live fade-handle drag | IU | `timeline/actions.ts`, `VideoTrack.tsx` | Browser preview screenshot | P1 |
| OVL-05 | Modern animated overlay templates (gradient lower third, glass title, topic pill, code tip, warning note, subscribe badge); new animations Pop, Slide ↓, Slide →; gradient / accent bar / border styles | IU | `lib/templates.ts`, `lib/raster.ts`, `lib/anim.ts` (tests), `compile.rs` (test + real ffmpeg render of the pop/slide expressions) | Hands-on export of each template | P1 |
| OVL-06 | Video clips on tracks (B-roll / picture-in-picture, MP4/MOV/M4V/WebM): PiP box with the clip aspect, Full frame / PiP buttons, trims like media (start edge moves the in-point), same animations as overlays, clip audio 0–200 % (muted by default); export plays the clip frames at output time and mixes its audio; file only read, never an export alias | IU | `OverlayKind::Video` + `VideoClipSource`, `validate_clip`, `probe_clip`, compile test `video_clips_play_at_output_time_with_their_audio_and_hidden_tracks_stay_out`, real-ffmpeg `synthetic_video_clip_on_a_track_and_in_place_dip_export`, `ClipVideo.tsx`, `clip.test.ts` | MKV clips not accepted (no preview proxy); blur animation on clips is a CSS approximation in preview; hands-on check in the app window | P1 |
| ED-02 | Crop, rotate, flip, PiP, keyframes, freeze, reverse | NI | — | P3 (not in lecture core) | P3 |
| ED-03 | Speed control | PI | `Op::SpeedRange` only for approved silent gaps | General clip speed P3 | P3 |
| FX-01 | Lecture fade in/out; join crossfade/dip/zoom/blur/cut with clamping over speech | VC | `layout.rs` tests, synthetic export test | Preserve | — |
| FX-02 | Blur/brightness/contrast/saturation/LUT/vignette | NI | — | P3; avoid in educational presets | P3 |

## §6 Silence detection
| ID | Capability | Status | Evidence | Action | Pri |
|---|---|---|---|---|---|
| SIL-01 | Floor-relative threshold (no fixed dBFS), min speech run, lead-in/tail padding | VC | `analysis/audio.rs`, `edge.rs` tests; lecture-12 run | Preserve | — |
| SIL-02 | Start/end trim suggestions (Safe Review) | VC | synthetic + real lecture runs | Preserve | — |
| SIL-03 | Mid-part silent pauses, review-only, cut or speed-up | **BR → fixed** | DB CHECK rejected `silent_gap`, so analysis failed on any part with a ≥3.6 s pause. Fixed by migration v2; regression tests `all_analysis_suggestion_kinds_can_be_stored`, `migration_keeps_existing_suggestions` | Verify on a real lecture with pauses | P0 |
| SIL-04 | Screen-activity check on suggested ranges (tile diff, webcam masks) | VC | `analysis/screen.rs`; lecture-12 evidence | Preserve | — |
| SIL-05 | Neural VAD (Silero) | NI | energy-based only | Needs ONNX runtime decision | P2 |
| SIL-06 | Silence preview / selective removal / shortening | PI | "Show" seeks to range; per-item approve; speed-up = shortening | Before/after preview NI | P2 |

## §7 Transcription · §8 Fumbles · §11 Captions · §12 Transcript editing
| ID | Capability | Status | Evidence | Action | Pri |
|---|---|---|---|---|---|
| TRN-01 | Local STT engine | **VC (engine) / IU (app)** | Owner-authorized `brew install whisper-cpp` (1.9.6) + `ggml-large-v3-turbo-q5_0.bin`. `transcribe/whisper.rs`: 16 kHz extract → whisper-cli (`-ojf -nfa -dtw` word timing, vocabulary prompt) as a cancellable job. `tests/transcribe.rs` (opt-in): English with 20 s leading silence → first word at true time (DTW); Hindi → Devanagari, `language=hi` | Run on a real lecture part in the app; measure WER on labeled Hinglish | P1 |
| TRN-02 | Transcript storage with stable segment/word IDs | VC | migration v4 `transcripts`; ids `w<n>`/`s<n>`; cache key = media+model+language+vocabulary; hallucination guard marks words over measured silence | — | P1 |
| FUM-01 | Filler / repeated-word / retake detection (rule-based, Hindi + English + Hinglish markers) | **IU** | `transcribe/detect.rs` 9 unit tests incl. real whisper output shape; real-engine test finds the spoken "sorry" correction. Not measured on real lectures | Label real lectures; measure precision (PRD §18) | P1 |
| FUM-02 | AI fumble review (any provider) | IU | `ai/tasks.rs` `map_fumbles`: proposals kept only if they match exact contiguous transcript words; kind `ai_cut`, always review-only. Local 2B model run: structurally valid, low quality (missed the real retake) | Prefer a stronger model; measure | P2 |
| FUM-03 | Review UI + apply as reversible cut | IU | Review → Speech edits (struck removed text → kept text); approve = `RemoveRange` (40 ms minimum), protection and stale-revision checks; refuses cuts whose rounding would drop an unselected word | Hands-on in app | P1 |
| CAP-01 | SRT / VTT from the edited timeline | VC (logic) | `transcribe/captions.rs` tests (cuts dropped, speed mapping, 2×42 wrapping); export with source-alias and overwrite checks | Hands-on | P2 |
| CAP-02 | Soft caption track in MP4 (`mov_text`, language tag) | VC | `tests/pipeline.rs`: ffprobe sees `mov_text` `hin`, Devanagari text round-trips | — | P2 |
| CAP-03 | Burned-in captions | BL | this FFmpeg has no libass/drawtext; would need the PNG raster overlay path | Decide if needed | P3 |
| TXE-01 | Transcript panel: search, click-to-seek, live word highlight, select → cut, correct words | IU | `TranscriptPanel.tsx`, `lib/transcript.ts` (3 tests); backend `cut_words`, `correct_word` | Hands-on in app | P1 |

## §9 Screen activity · §26 Safety
| ID | Capability | Status | Evidence | Action | Pri |
|---|---|---|---|---|---|
| SCR-01 | Frame/tile difference with webcam masking | VC | `analysis/screen.rs` tests; lecture-12 part 3 typing detected | Preserve | — |
| SCR-02 | OCR, code/terminal/slide classification, per-segment webcam layout detection | NI | tesseract is installed locally (not integrated) | M3 | P2 |
| SAFE-01 | Protected ranges override suggestions | **NI → implemented** | `policy.rs`, migration v3, enforced in `resolve_suggestion` and `approve_all_safe`; test `protected_ranges_win_over_suggestions` | Hands-on UI check | P0 |
| SAFE-02 | Suggestions scoped to their project | **BR → fixed** | `get_suggestion` ignored project id; now `WHERE project_id=?`; asserted in tests | — | P0 |
| SAFE-03 | Confidence categories from evidence (safe / needs review / high-risk / rejected) | PI | safe vs needs-review + protected (kept); no high-risk class | Add when more detectors exist | P2 |
| SAFE-04 | Qualified Auto | NI (intentionally locked) | AGENTS rule 3 | Needs labeled lectures (M5) | P3 |

## §10 Audio
| ID | Capability | Status | Evidence | Action | Pri |
|---|---|---|---|---|---|
| AUD-01 | Waveform visualization | VC | 20 ms peak bins, `AudioTrack.tsx` | Preserve | — |
| AUD-02 | Loudness normalization with presets (YouTube −14, Course −16, Podcast −16/LRA 7) | **NI → implemented** | `render/loudness.rs` (two-pass, linear when possible, before lecture fades), post-render measurement in validation + cut report; test `synthetic_loudness_normalized_export`: −32.4 LUFS source → −16.04 / −14.04 LUFS | Hands-on export from the app | P1 |
| AUD-03 | Join audio smoothing (fades over non-speech) | VC | layout tests, lecture-12 | Preserve | — |
| AUD-04 | Voice clean-up on export: high-pass + adaptive FFT denoise (Light), + gentle compressor (Voice) | **IU** | `compile::cleanup_filter`, applied before loudness in render and measurement graphs; real-ffmpeg test: Voice + Course → −16.03 LUFS, A/V 13.100 s | Listen on a real lecture; no gate (never mutes speech) | P2 |
| AUD-06 | Declick ramps at hard cuts | VC | `layout::DECLICK_US` 8 ms at every zero-length join, shared by preview mix and render | — | P1 |
| AUD-07 | EQ, de-ess, ducking, music bed | NI | — | — | P3 |
| AUD-05 | Clipping detection | PI | export fails if output true peak > 0 dBTP when loudness is on | Extend to analysis | P2 |

## §16 Chapters & content
| ID | Capability | Status | Evidence | Action | Pri |
|---|---|---|---|---|---|
| CHP-01 | Chapters on the edited timeline (per part + OBS markers) | **NI → implemented** | `timeline/chapters.rs` tests (cut/speed mapping, ≥10 s merge, YouTube rules); `source_to_output` round-trip test | Hands-on UI check | P1 |
| CHP-02 | Rename chapters (undoable), copy YouTube text, embed in MP4 | **NI → implemented** | `Op::SetChapterTitle`; `ChaptersPanel.tsx`; ffprobe sees embedded chapters in integration test | — | P1 |
| CHP-03 | AI titles, YouTube description (+ chapter times), tags, summary, learning outcomes, quiz, chapter titles | **IU** | `ai/tasks.rs` strict JSON schema + sanitiser (chapter keys must match; quiz answers in range); stored in `ai_content`, editable in AI tab; chapter titles applied as one undoable revision. Real local-model run passes; 2B model invented tags and one wrong quiz key → UI labels output a draft | Try with Claude; hands-on | P2 |
| CHP-04 | **AI topic chapters with timestamps** (new topic → new chapter inside a part; YouTube timestamp list) | **IU** | `ai/tasks.rs` `topics_request`/`parse_topics`/`space_topics` (AI names numbered lines only; times from our cues → `output_to_source`; ≥2 min apart and from part starts; max 40). `Timeline::chapter_marks` + `Op::SetChapterMarks` (source-anchored, follows cuts, undoable); test `topic_marks_follow_cuts_rename_and_skip_when_cut_out`. Approved topics replace part-name and recording-marker chapters; first topic at 0:00 (test `topic_marks_replace_part_chapters_follow_cuts_and_skip_when_cut_out`). Real Ollama `qwen3.5:2b`: valid line numbers, but inconsistent (one run 7 topics, another 2 — under YouTube's minimum of 3) | Try with Claude on a real lecture | P1 |
| AUTO-01 | **One-click Auto Edit → approve** (analysis, transcription + speech edits, AI publish pack + topics, optional AI fumbles) | **IU** | `auto_edit.rs` job `auto_edit` (steps skip with reason; failures do not stop later steps; cancel); `service::approve_many` = one undoable revision, protected items stay pending (test `approve_many_is_one_undoable_revision_and_skips_protected`); Review → Auto Edit card, “Approve all N edits”, “Cut all speech edits”; AI tab → YouTube publish kit (title pick, description + timestamps, tags, Copy all) | Hands-on in app on a real lecture | P1 |

## §13–15 Overlays, visuals, zoom
| ID | Capability | Status | Evidence | Action | Pri |
|---|---|---|---|---|---|
| OVL-01 | Text/image overlays, templates, animations, z-order, preview/export parity via shared PNG raster | VC | compile tests, synthetic export | Preserve | — |
| OVL-02 | AI-generated overlays, collision checks over code | NI | — | M5/M6 | P3 |
| VIS-01 | Diagrams (Mermaid/SVG), B-roll, provenance | NI | — | P3 | P3 |
| ZOOM-01 | Context-aware zoom/spotlight | NI | — | P3 | P3 |

## §17 Presets · §18 EDL · §19 Non-destructive
| ID | Capability | Status | Evidence | Action | Pri |
|---|---|---|---|---|---|
| EDL-01 | Single canonical EDL: immutable revision snapshots + typed ops, integer µs, half-open | VC | `timeline/*`, proptest | Preserve; no second model | — |
| EDL-02 | Source↔output mapping both directions | VC | `output_to_source`, new `source_to_output` + round-trip test | — | — |
| EDL-03 | Per-operation origin/reason/evidence records (`edit_operations`) | PI | op + label + actor stored per revision; no evidence refs | Extend when AI suggestions exist | P2 |
| NDE-01 | Originals never modified; output alias refused; temp + atomic rename | VC | `check_destination` test, sha256 checks in lecture-12 run | Preserve | — |
| NDE-02 | Schema migrations with backup | **PI → done** | `backup_before_migration` (VACUUM INTO), tests + real-DB copy | — | — |
| NDE-03 | Project duplication, snapshots UI, crash recovery of edits | PI | revisions persist per edit; interrupted jobs reconciled; no duplicate-project | P2 | P2 |
| PRE-01 | Editing presets (Course/YouTube/Podcast/Shorts/Custom) | PI | export presets + loudness presets only | Needs detectors first | P2 |

## §20 Export · §24 Jobs
| ID | Capability | Status | Evidence | Action | Pri |
|---|---|---|---|---|---|
| EXP-01 | MP4 H.264 (VideoToolbox/x264), HEVC (VT), original/1080p/720p/custom, fps, CRF/bitrate, AAC bitrate, in/out range, presets | VC | compile tests, synthetic + lecture-12 exports | Preserve | — |
| EXP-02 | Validation (streams, duration ±2 frames, A/V length, full decode) before atomic rename | VC | `export::validate`, runs | Preserve | — |
| EXP-03 | MKV/WebM/audio-only/1440p/4K presets, x265 software, ETA, export queue, retry | NI | ffmpeg has x265/VP9/Opus | P2 | P2 |
| EXP-04 | Chapters of part 1 leaking into the output at source times | **BR → fixed** | renders now pass `-map_chapters -1` unless chapters are embedded | — | P0 |
| JOB-01 | Persistent jobs, progress, cancel, restart reconciliation (interrupted ≠ succeeded) | VC | `state.rs`, db test | Preserve | — |
| JOB-02 | Retry, pause, dependencies, checkpoints | NI | — | P2 | P2 |

## §21 UI · §22–23 AI providers · §27–31
| ID | Capability | Status | Evidence | Action | Pri |
|---|---|---|---|---|---|
| UI-01 | Dark editor layout, Media/Overlays/Effects/Review/**Chapters** tabs, inspector, export dialog, settings, shortcuts | IU | rendered via mock-IPC headless check (2026-12-12); new Chapters/Protected UI not yet rendered | Hands-on check in app window | P1 |
| UI-02 | Text (transcript + captions) and AI tabs; Settings → Transcription, AI assistant | IU | typecheck/lint/build pass; not rendered in the app window yet | Hands-on | P2 |
| UI-03 | Light/dark/system theme, interface zoom (⌘+ / ⌘− / ⌘0), menu bar (File/Edit/Review/View/Help), resizable side panels | IU | `lib/appearance.ts`, `index.css` light palette, `components/ui/menu.tsx`, `TopBar.tsx`, `hooks/usePanelWidth.ts`, Settings → Appearance; right-click menus on timeline parts/overlays (ED-02) | Browser preview screenshots (dark, light, 120 % zoom, View menu); real window zoom not yet checked by hand | P1 |
| AI-01 | Providers: Claude (Anthropic), OpenAI, Gemini, local Ollama; keys in OS Keychain; consent; per-run cost cap; usage log | **IU** | `ai/mod.rs` request/parse tests per provider, retry test (529 → retry honouring `retry-after`; 401 and spend-cap 429 not retried) on a local mock server; real Ollama run passes. **Cloud providers not called** (no key; paid calls need the owner). OpenAI/Gemini request shapes written from memory, not checked against live docs | Owner: add a key in Settings → AI, press Test | P2 |
| AI-02 | Prompt-injection handling | IU | transcript wrapped as untrusted data; replies schema-validated and sanitised, never executed; local test with an injected instruction: not followed in content | — | P1 |
| PERS-01 | Feedback/personalization | NI | — | P3 | P3 |
| BAT-01 | Batch processing of multiple lectures | NI | — | M5 | P2 |
| SEC-01 | Narrow Tauri capabilities, no shell, argv arrays, path/alias checks | VC | `capabilities/default.json` (dialog + reveal only), `tools::cmd` arrays | Preserve | — |
| SEC-02 | Dependency audit, log redaction, retention | NI | `cargo audit`/`npm audit` not run | P2 | P2 |

## §32 Testing / evaluation
| ID | Capability | Status | Evidence | Action | Pri |
|---|---|---|---|---|---|
| TST-01 | Unit/property tests for timeline, intervals, mapping, migrations, policy, transcripts, AI parsing | VC | 105 Rust lib tests, 26 vitest | — | — |
| TST-02 | Real-ffmpeg integration tests (trim/join/speed/zoom/blur/loudness/chapters) | VC | `tests/pipeline.rs` | — | — |
| TST-03 | Labeled evaluation dataset, precision/recall metrics | BL | needs creator-labeled lectures (PRD §18) | — | P2 |
| TST-04 | A/V sync marker test, VFR fixture | NI | durations only | P1 for export trust | P1 |

## §37 Acceptance workflow (current state)
| Step | Result |
|---|---|
| 1 Import one-hour lecture | Pass on 3-part 23 min lecture 12 (2026-12-12); no 60-min real file available |
| 2 Metadata + preview assets | Pass (probe, filmstrip, waveform, proxy) |
| 3 Course Lecture mode | Not implemented as a mode; equivalent defaults exist |
| 4 Transcribe Hindi/English | **Implemented**; verified on synthesized en/hi speech; not yet on a real lecture |
| 5 Detect silence | Pass (edges + mid-part pauses; pause storage bug fixed today) |
| 6 Fumbles/retakes | **Implemented (review-only)**; rule-based + optional AI; accuracy not measured |
| 7 Protect silent coding | Partial: screen-activity flag + new creator-marked protected ranges; no automatic coding classifier |
| 8–10 Validated suggestions, review, apply | Pass for trims/pauses (review-only) |
| 11 Manual timeline edits | Pass for parts/overlays (single primary track) |
| 12 Captions/transitions/overlays | Transitions + overlays pass; SRT/VTT + soft MP4 captions implemented (burn-in blocked: no libass) |
| 13 Normalize audio | **Implemented today**; verified on synthetic media, not yet on a real lecture export |
| 14 Chapters | **Implemented today** (part/marker based, edited timeline) |
| 15 Preview | Pass in headless check; real-window check pending |
| 16–17 Export + validation | Pass (lecture 12) |
| 18 Sources unchanged | Pass (sha256, lecture 12) |
