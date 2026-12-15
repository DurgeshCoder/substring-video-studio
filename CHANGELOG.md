# Changelog

## Unreleased (2026-12-15)
### Added — editing
- Background music: a Music track under the lecture audio. Add an MP3/M4A/WAV/FLAC/OGG/AIFF file (File → Add background music…, the + on the Music track, or ⌘⇧M), drag to move, drag edges to trim, set volume (default 20 %, under the voice), fade in/out, mute or remove. The export mixes it under the normalized lecture audio and follows the lecture fades; the music file is only read.
- Preview speed: watch and edit at 1.25×, 1.5× or 2× (buttons next to the play controls, View → Preview speed, Shift+. / Shift+,). Only the preview plays faster; the export is unchanged.
- Right-click a part on the timeline: split here, split at playhead, duplicate, move earlier/later, speed (1×–4×), mute or volume (50–200 %), delete. The same controls are in Properties → Clip; ⌘D duplicates the selected part.
- Overlay tracks: "Add track", rename (double-click), hide (also left out of the export), lock, and remove an empty track. Up to 12 tracks.
- Six modern animated overlay templates (gradient lower third, glass title, topic pill, code tip, warning note, subscribe badge) and three new animations: Pop, Slide ↓, Slide →. Text overlays can have a gradient background, an accent bar and a border.
- Smoother splitting: the blade tool shows where the cut lands (frame timecode), splits land on frame starts, and the fade handles update live while dragged.

### Added — tracks
- Tracks hold anything: every track above the lecture can carry text, images, **video clips** and **audio** side by side. Use the + on a track (Text, Image…, Video clip…, Audio…), File → Add video clip… (⌘⇧B) or Add audio… (⌘⇧M). Drag items along a track or onto another track; hidden tracks are left out of the preview and the export, sound included. The separate Music row is gone; music clips now sit on normal tracks.
- Video clips (B-roll, picture-in-picture; MP4/MOV/M4V/WebM): placed bottom-right with their aspect kept, Full frame / Picture-in-picture buttons, the same in/out animations as overlays, trimming moves the in-point in the file, and the clip's own audio can be raised from muted (default) up to 200 %. The clip file is only read.

### Fixed
- Transitions at cuts now show: a crossfade/zoom/blur/dip on a cut with speech on both sides (a split or a mid-lecture cut) used to silently play as a hard cut, because overlapping would mix words. It now plays as a quick dip through black in place (≤0.2 s each side, no time removed, audio untouched), the same in preview and export.
- Preview playback no longer freezes at some cuts. The preview clock used to wait indefinitely for a video that was seeking or had reached the end of its file; now it waits at most 0.4 s, then keeps running and lets the video catch up. A third video element preloads the next part (also when it comes from the same file) 4 s ahead, so most cuts do not need to seek at all. Export is unaffected.

### Changed
- Renamed to **AI Video Studio** with the new logo: app icon (macOS, Windows), window title, home screen and browser tab. Bundle identifier `com.lcwd.studio` is unchanged, so existing projects, settings and saved AI keys stay where they are.

### Added — interface
- Light theme, dark theme and "same as system" (Settings → Appearance, sun/moon button in the top bar and home screen, ⌘⇧L / Ctrl+Shift+L).
- Interface zoom 70–150 %: ⌘+ / ⌘− / ⌘0 (Ctrl on Windows), View menu or Settings → Appearance. Remembered between sessions.
- Menu bar in the editor (File, Edit, Review, View, Help) listing every editing operation with its shortcut.
- Side panels can be resized by dragging their edge (double-click resets); widths are remembered.
- Cleaner top bar: one "N to review" button, undo shows what it will undo, panel toggles grouped. Part names in Media wrap instead of being cut off.

### Fixed
- Timestamps no longer use part file names: once topic chapters are approved they are the only chapters (part names and recording markers are not used); the first topic is moved to 0:00. The publish kit leaves timestamps out until topic chapters are approved.
- AI requests sent the Content-Type header twice, so OpenAI rejected every call with "you must provide a model parameter". Now sent once; regression test covers all four providers.
- Analysis failed on any part with a long mid-part pause: the database refused `silent_gap` suggestions. Migration v2 rebuilds the suggestions table (rows kept).
- Resolving a suggestion now checks that it belongs to the open project.
- Exports no longer copy part 1's own chapter markers (at source times) into the output.

### Added
- Auto Edit (Review tab): one click runs edge/pause analysis, transcription with filler/repeat/retake detection, the AI publishing pack and optional AI fumble review. Nothing is applied until you approve; "Approve all N edits" applies them as one undo step and leaves protected ones pending.
- AI topic chapters: the AI names the transcript line where each new topic starts; timestamps come from the transcript, chapters are approved in the AI tab and follow later cuts.
- YouTube publish kit in the AI tab: pick a title, copy description with timestamps and tags, or copy all.
- Database backup before any schema upgrade (`<db>.pre-vN.bak`).
- Loudness normalization on export: Off / Course (−16 LUFS, −1.5 dBTP) / YouTube (−14 LUFS, −1 dBTP) / Podcast (−16 LUFS, LRA 7). Two-pass EBU R128; the output is measured again and the result is stored in the export validation and cut report. Exports whose normalized audio clips (> 0 dBTP) fail validation.
- Chapters tab: one chapter per recorded part plus OBS chapter markers, timed on the edited lecture (follows trims, cuts and speed-ups). Rename (undoable), copy "00:00 Title" lines for YouTube, and embed chapters in the exported MP4.
- Protected ranges: mark In → Out around content that must stay (silent coding, a diagram). Suggestions overlapping a protection cannot be applied, are skipped by "approve all", and show as Protected. Protections survive undo and re-analysis.
- Transcription on this computer with whisper.cpp (Homebrew) — Hindi, English and Hinglish, word-level timing, technical vocabulary. Audio never leaves the machine.
- Text tab: searchable transcript; click a word to jump; shift-click to select and cut words (one undo step); double-click to correct spelling; cut words shown struck through; captions (.srt / .vtt) timed on the edited lecture.
- Review → Speech edits: fillers, accidentally repeated words, and retakes ("sorry…", "nahi…", restarts), all review-only.
- AI tab (optional): Claude, OpenAI, Gemini or local Ollama writes title options, YouTube description (copied with chapter times), tags, summary, learning outcomes, a quiz and chapter titles, and can propose fumbles for review. API keys are stored in the macOS Keychain; cloud use needs an explicit consent switch; each run stops before passing a cost limit.
- Export: soft caption track, voice clean-up (Light / Voice), hard cuts get an 8 ms declick ramp.

### Changed
- "aa" is no longer a default filler word (it is Hindi for "come").

### Database
- Schema v2 (suggestion kinds), v3 (`protected_ranges`), v4 (`transcripts`, speech suggestion kinds, `ai_usage`, `ai_content`), v5 (`ai_cut` kind). Verified on a copy of a real database (v2 → v5, counts unchanged).

## 2026-12-12
- Windows support and release workflow; rename to Substring Video Studio; Camtasia shortcuts; silent pauses in Review; speed-up; zoom/blur animations; Build 1 (see PROJECT_PLAN evidence log).
