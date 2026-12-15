# Substring Video Studio
**Record. Automate. Publish.**

Local-first AI video editor for educators, optimized for long programming lectures. Intended to remove confirmed dead air and retakes while retaining speech, silent coding and useful demonstrations; add text/images and export high-quality video. Build 1 is implemented and tested locally (see PROJECT_PLAN.md); current status per requirement is in FEATURE_STATUS.md.

## Documentation
- [PRD](PRD.md): v2.0, final for Build 1; §0 = frozen Build 1 scope; §18 = production accuracy gates.
- [Architecture](ARCHITECTURE.md): modules, timeline, IPC, multimodal analysis, render pipeline; §12 = final Build 1 decisions.
- [UI design](UI_DESIGN.md): professional editor layout, panels, export dialog, settings, shortcuts.
- [Database design](DATABASE_DESIGN.md): SQLite model and migration guidance.
- [Project plan](PROJECT_PLAN.md): implementation milestones and test gates.
- [Agent instructions](AGENTS.md): mandatory coding rules and first task.
- [Feature status](FEATURE_STATUS.md): evidence-based status matrix against the master prompt.
- [Codebase analysis](CODEBASE_ANALYSIS.md): code map, defects found, technical debt.
- [Changelog](CHANGELOG.md).

## Planned stack
Tauri 2.13, React 19 + TypeScript + Vite + Tailwind v4 + Radix, Zustand, Rust (rusqlite, tokio, reqwest, keyring), FFmpeg/FFprobe, local whisper.cpp for transcription, and optional AI providers (Ollama locally; Claude, OpenAI or Gemini with your own key). Editing and transcription are offline, with no API subscription.

## Getting started
Prerequisites (macOS Apple Silicon is the first target): Node 24+, Rust stable, Xcode command-line tools, FFmpeg/FFprobe (`brew install ffmpeg`).

```
npm install
npm run tauri dev          # run the desktop app in development
npm run tauri build        # build Substring Video Studio.app (+ dmg)
```

Checks: `npm run lint`, `npm run typecheck`, `npm test`, `npm run build`, `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`, `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`, `cargo test --manifest-path src-tauri/Cargo.toml`.
Opt-in real-engine tests (need whisper-cpp, its model and Ollama; nothing is uploaded): `cargo test --manifest-path src-tauri/Cargo.toml --test transcribe --test ai_local -- --ignored --nocapture`.
Real-lecture acceptance (needs the 12.x files in the repo root; reads them only): `LCWD_ACCEPTANCE_OUT=/some/dir cargo test --release --manifest-path src-tauri/Cargo.toml --test pipeline real_lecture_12 -- --ignored --nocapture`.

### Transcription (optional, local)
`brew install whisper-cpp`, then put a multilingual ggml model (recommended `ggml-large-v3-turbo-q5_0.bin`) in the app's models folder (`~/Library/Application Support/com.lcwd.studio/models/`). Settings → Transcription shows whether the engine and model were found. Use the **Text** tab to transcribe, search, correct words and cut selected words; Review then lists filler, repeat and retake suggestions (review-only).

### AI (optional)
Settings → AI: choose a provider. **Ollama** runs on this Mac (no key, nothing uploaded). **Claude / OpenAI / Gemini** need your API key, which is stored in the macOS Keychain (never in the database or logs), plus the "allow sending transcript text" consent and a per-run cost cap. Only transcript text is sent, never media. Press **Test** to check the connection. The **AI** tab then makes titles, a description, chapter titles, notes and a quiz, and can suggest fumbled takes for Review.

## Intended workflow
Core (v1.4): import a lecture's OBS parts → order by file name → trim the silent start/end of every part → join → fade-in/fade-out (optional title card) → validate and export MP4. Export can normalize loudness (Course −16 / YouTube −14 LUFS) and embed chapters; mark protected ranges so suggestions never touch them. Optional: overlays, retake suggestions, mid-lecture silence removal (P2, off by default). Originals untouched. Save reusable course presets and batch jobs. Qualified Auto stays disabled until held-out accuracy gates pass and creator opts in.

## Local data and privacy
Use OS app-data for SQLite, project cache, logs and models; source videos remain in user-selected folders; output to explicit destination. Keep recordings, transcripts, secrets, local DB, model binaries and generated renders out of Git. Cloud analysis is optional and requires consent, configured cost cap and secure credentials. Electricity/hardware and optional AI API fees are separate from free local processing.

## Development status and open decisions
Build 1 is implemented (see PROJECT_PLAN.md Build 1 status and evidence log). First target is macOS on Apple Silicon (dev host: M2 Pro, 16 GB). One real OBS lecture sample has been probed; findings are in PRD §16.1 and the evidence log in PROJECT_PLAN.md. Exact package versions, provider selection, licensing, more representative recordings and accuracy validation are pending. Initial manual editor and safe review precede qualified production automation. Only the lecture-12 acceptance run has been measured; no labeled accuracy benchmark exists yet. See PROJECT_PLAN.md for milestones and acceptance tests.

## Agent kickoff prompt
```text
Read AGENTS.md, PRD.md (§0 Build 1 scope, §6.1–6.2, §18), ARCHITECTURE.md (§12), UI_DESIGN.md, DATABASE_DESIGN.md and PROJECT_PLAN.md. Treat them as the implementation contract. Implement Build 1 following the PROJECT_PLAN work order, with working code and real tests at every step. Preserve all original media. Show unbuilt features as disabled, never mocked. Record exact commands and outcomes, and stop after the Build 1 acceptance run on lecture 12.
```
