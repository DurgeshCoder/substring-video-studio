# Codebase Analysis

Audit date: 2026-12-14 · Base revision `2d08457` · Requirement-level status lives in [FEATURE_STATUS.md](FEATURE_STATUS.md); the backlog in [PROJECT_PLAN.md](PROJECT_PLAN.md). This file describes what the code *is*, not what the specs intend.

## 1. Stack as built
| Layer | Actual |
|---|---|
| Shell | Tauri 2.13; capabilities: core, dialog open/save/ask/message, reveal-in-dir. No shell/fs plugin. Asset protocol scoped at runtime to imported media and cache dirs |
| Frontend | React 19, TypeScript (strict), Vite 8, Tailwind 4, Radix primitives, Zustand 5, sonner, lucide. Vitest 5 |
| Backend | Rust 2024 edition; rusqlite 0.37 (bundled), tokio, serde, uuid, sha2, fs4, thiserror |
| Media | System ffmpeg/ffprobe resolved by path (Settings or PATH), version-checked (`tools.rs`). Local host: ffmpeg 8.1.1 with VideoToolbox, x264/x265, VP9/Opus, loudnorm/afftdn/arnndn; **no libass, no whisper filter** |
| AI | None. No network calls anywhere (local-only by construction) |
| Platforms | macOS Apple Silicon primary; release workflow builds macOS universal + Windows (`.github/workflows`), Windows not hands-on verified |

## 2. Module map
```
src-tauri/src/
  lib.rs          Tauri setup + command registry (the only IPC surface)
  commands.rs     thin typed commands → service
  service.rs      orchestration: projects, import, edits, suggestions, protections, chapters, analysis job, export job
  state.rs        AppState (one SQLite connection behind a mutex), job manager, cancellation, bounded workers (1 analysis, 1 render)
  db.rs           migrations (v1 base, v2 suggestion kinds, v3 protected_ranges), backup-before-migrate, queries
  policy.rs       protected-range rules shared by every suggestion-apply path
  timeline/       model (EDL: parts, joins, fades, overlays, chapter titles), ops (validated, atomic), layout (output timing, join clamping, mappings), chapters
  analysis/       audio (streamed s16 → RMS windows, waveform peaks), edge (trim/pause proposals), screen (tile-diff activity)
  media/          probe (ffprobe JSON), thumbs (filmstrip, preview proxy)
  render/         compile (timeline → ffmpeg argv + filter graph), export (run, progress, validate, chapters), loudness (two-pass EBU R128)
src/
  features/{home,editor,media,player,timeline,overlays,transitions,review,chapters,inspector,export,settings,jobs,help}
  stores/{app,editor}.ts   Zustand; editor store holds the current snapshot, never authoritative
  ipc/{api,types}.ts       hand-mirrored DTOs (no codegen)
  lib/                     timecode, shortcuts, animation curves (mirrored by render), raster, protection mirror
```

## 3. Editing model (canonical EDL)
- One timeline per project; every edit is a typed `Op` applied by `timeline::apply` (pure, validated, atomic for batches) and committed as an immutable JSON snapshot row in `revisions` with `parent_seq` (branching undo; redo follows newest child). Stale writes rejected via `expected_seq`.
- Times are integer µs, half-open ranges. Output timing is derived (`timeline::layout::compute`) from the snapshot + speech evidence, and is shared by preview and render — there is no second timing model.
- Protected ranges (`protected_ranges`) are deliberately **outside** revision history: undo never removes a protection.

## 4. Defects found in this audit
| # | Defect | Impact | Fix |
|---|---|---|---|
| 1 | v1 `suggestions.kind` CHECK allowed only `trim_start/trim_end`; analysis writes `silent_gap` | Analysis of any part containing a ≥3.6 s pause failed with a constraint error — the creator's pause feature could not work on real lectures with pauses (lecture 12 had none, so the acceptance run missed it) | Migration v2 rebuilds the table, rows preserved; regression tests |
| 2 | `resolve_suggestion` looked up suggestions by id only | A suggestion id from another project could be resolved against this project (no data loss observed, but violates proposal validation) | Project-scoped lookup |
| 3 | Renders did not set `-map_chapters` | ffmpeg copies chapters from input 0 (part 1, at *source* times) into the output — wrong positions after trims for OBS recordings with markers | `-map_chapters -1` unless chapters are embedded deliberately |
| 4 | Migrations had no backup step (DATABASE_DESIGN §1 requires one) | Risk to the only project database on upgrade | `VACUUM INTO <db>.pre-vN.bak` before upgrading an existing DB |

## 5. Reusable building blocks
- `policy::output_range_to_source`, `layout::source_to_output/output_to_source`: use these for any future feature that converts between edited and source time (captions, transcript selection, chapters).
- `render::compile` emits an audio-only measurement graph when loudness is on; further audio analyses of the *edited* lecture can reuse it.
- `analysis::audio::scan` streams any audio track at 16 kHz mono without buffering the file — a suitable feeder for a future VAD/STT engine.

## 6. Technical debt and risks
- **Single primary track.** The EDL is a sequence of parts plus overlays, not a general multi-track NLE. MP §5 asks for multiple video/audio tracks; adding them is an architectural change to `model.rs`, `layout.rs`, `compile.rs` and the preview mixer. Needs an owner decision before work starts (risk: duplicate timeline models).
- `service.rs` (~1.2k lines) mixes orchestration for every feature; split by feature (export, analysis, review) when next touched.
- IPC types are hand-mirrored (`src/ipc/types.ts`); drift is caught only by manual review. Consider ts-rs.
- One SQLite connection behind a `Mutex`: fine for single user; long queries block IPC.
- No A/V sync marker test and no VFR fixture: validation compares durations only.
- Hands-on verification inside the real app window has never been recorded; UI evidence comes from a mock-IPC headless check.
- Local STT is the gate for most AI requirements (§7, §8, §11, §12, content generation) and is blocked on an owner-approved engine/model install.
