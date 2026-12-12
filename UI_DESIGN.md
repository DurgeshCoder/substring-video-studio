# Substring Video Studio — UI Design Specification
Version 1.0 | Final for Build 1 | Companion to PRD v2.0 and ARCHITECTURE v2.0

## 1. Design goals
- Look and behave like a professional, current video editor (the familiar NLE layout used by modern desktop editors). A creator who has used any mainstream editor should feel at home in minutes.
- Show everything in one workspace: all lecture parts, the joined timeline, trims, transitions, overlays and their animations, and export state.
- Make the core workflow one obvious path: **Import parts → Auto trim & join → Review → Add overlays (optional) → Export.**
- Never fake functionality. A panel or control whose feature is not yet built is shown disabled, with a "Coming in a later build" tooltip. It never shows fake data or fake progress (AGENTS.md rule 6).

## 2. Visual language
| Aspect | Decision |
|---|---|
| Theme | Dark by default (editor standard; footage colours read correctly), light theme optional in Settings |
| Palette | Neutral greys for surfaces (about 4 elevation steps), one accent colour for primary actions/playhead/selection, semantic colours: green = kept/approved, amber = needs review, red = removed/error, blue = overlay, violet = transition |
| Typography | System UI font (SF Pro on macOS) for UI; tabular/monospace digits for timecodes; Devanagari-capable font available for overlays |
| Density | Compact, editor-grade density; 13 px base UI text, scalable via Settings (90–130%) |
| Icons | One consistent outline icon set (e.g. lucide) |
| Motion | Subtle 120–200 ms UI transitions; respect macOS "Reduce motion" |
| Components | Tailwind + shadcn/ui (Radix primitives) for accessible menus, dialogs, sliders, tabs, tooltips |
| Accessibility | Visible focus rings, WCAG AA contrast for text, every action reachable by keyboard, tooltips show shortcuts |

## 3. Screens
1. **Home / Project library**: recent projects (thumbnail, name, duration, last opened, missing-media badge), New Project, Open, and a large drop zone ("Drop lecture parts or a folder here"). New Project asks for name and course preset.
2. **Editor workspace**: the main screen (§4).
3. **Export dialog**: modal over the editor (§6).
4. **Settings**: a separate window/page with sections (§7).
5. **Job / Activity drawer**: slide-up panel listing analysis/export jobs with progress, cancel, logs and retry.

## 4. Editor workspace layout

```
┌──────────────────────────────────────────────────────────────────────────────────┐
│ ◧ Substring Video Studio   Lecture 12 – Bean Scopes ▾   ↶ ↷   Safe Review ●   ⚙   [ Export ]│  Top bar
├───────────────┬──────────────────────────────────────────────┬───────────────────┤
│ [Media]       │                                              │ INSPECTOR         │
│ [Overlays]    │                 PREVIEW                      │ (context-aware)   │
│ [Transitions] │          16:9 player, safe-zone guides,      │                   │
│ [Review  3]   │          overlay drag/resize handles         │ Clip / Overlay /  │
│               │                                              │ Transition /      │
│  Left panel   │  ⏮ ◀︎◀︎  ▶︎  ▶︎▶︎ ⏭   00:04:12:15 / 00:21:30:00   │ Project           │
│  (tabs)       │  Fit ▾   🔊 ───●──   ⛶                        │                   │
├───────────────┴──────────────────────────────────────────────┴───────────────────┤
│ ▸ ✂ ⌖ ⇆  Snap ●   Zoom ───●────            [Auto trim & join]  [Re-analyze]       │  Timeline toolbar
│ 00:00     01:00     02:00     03:00 ... ruler + markers + playhead ▼             │
│ T1  ░░[Title]░░░░░░░░░░░░░░░[Label]░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░   │  Text overlays
│ I1  ░░░░░░░░░░░░░░░░[diagram.png]░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░   │  Image overlays
│ V1  ▨[ 12.1 BeansScope … ]▨◇▨[ 12.2 ]▨◇▨[ 12.3 ]▨                                │  Lecture parts
│ A1  ▨▁▃▅▇▅▃▁▂▅▇▆▃▁ ▨◇▨▁▂▅▇▅▂▁ ▨◇▨▃▅▇▅▃▁▨  (waveform)                          │  Audio
└──────────────────────────────────────────────────────────────────────────────────┘
▨ = trimmed-away edge (hatched, collapsible)   ◇ = join transition   ░ = empty track
```

All panels are resizable with drag splitters; the left panel and inspector collapse (⌘1/⌘2) for a bigger preview. Layout is saved per user.

### 4.1 Top bar
Project name (rename inline), undo/redo, mode badge (Safe Review / Manual; Qualified Auto shown disabled until qualified), activity indicator (opens job drawer), Settings gear, primary **Export** button.

### 4.2 Left panel tabs
**Media**
- Ordered list of lecture parts: thumbnail strip, order number, file name, duration, format badges (1080p30, H.264, AAC).
- Status chip per part: Analyzing / Trims suggested / Approved / Missing media.
- Drag to reorder. An "Order by file name" button applies numeric order (12.2 < 12.10).
- A banner asks for confirmation when the order is ambiguous.
- Import button and drop zone; Finder drag-and-drop supported.
- Double-click previews the source in the player (source mode).

**Overlays** (overlay library, drag-and-drop)
- Sections:
  - Text: Title, Subtitle, Lower third, Label, Callout/Arrow label, Code caption.
  - Images: user images/diagrams (PNG/JPEG/SVG), imported via button or Finder drop.
  - Shapes: rectangle highlight, arrow (P1, disabled in Build 1 if not built).
- Each item shows a live mini preview, including its in-animation on hover.
- Drag onto the preview (places at that position, starting at the playhead) or onto a timeline track (placed at the drop time). Nothing is inserted automatically.

**Transitions & Animations**
- Lecture fade-in, lecture fade-out, and join transition (Crossfade (default), Dip to black, Cut). Each shows a preview thumbnail and duration.
- Drag a transition onto a join on the timeline to change it, or click "Apply to all joins".
- Overlay animations (In/Out): None, Fade, Slide up, Slide left, Scale (subtle), Typewriter (text). Drag onto an overlay clip or choose in the inspector.

**Review** (badge with count of pending items)
- Chronological list of suggestions: start/end trims per part, edge activity warnings, ordering questions.
- Each item shows the reason (e.g. "Silence 0.00–0.84 s, no screen activity") and lets the user play it with context, Approve, Reject, or Adjust (opens the trim handles on the timeline).
- Bulk "Approve all safe trims" excludes items flagged for review.

### 4.3 Preview (center)
- Plays the **edited output** (program mode): trims, joins, transitions, overlays and animations, as close as possible to the render.
- Toggle to source mode for the selected part.
- Transport: play/pause, frame step, jump to previous/next join, loop selection, playback speed, timecode (HH:MM:SS:FF) with click-to-type seek, and volume.
- Fit/100%/zoom selector, safe-zone and teaching-region overlay toggle, and full-screen preview.
- Overlays are directly manipulable: select, drag, resize with handles, snap to safe-zone guides and centre lines, plus a rotation handle (P1).
- A warning outline appears when an overlay covers the teaching region (PRD §18.6).

### 4.4 Inspector (right, context-aware)
| Selection | Controls |
|---|---|
| Lecture part (clip) | Source file and path, format info, source in/out, start trim and end trim (with detected values, reasons and "Reset to detected"), retained duration, edge padding, volume |
| Join transition | Type (Crossfade/Dip/Cut), duration slider (0.1–1.0 s, default 0.4 s), "fitted to padding" indicator if clamped, Apply to all |
| Text overlay | Text (multi-line, Hindi/English), font family/weight/size, colour, background (none/solid/rounded box, opacity), padding, alignment, shadow/outline, position (x, y normalized + presets: top/centre/lower third), start/end time and duration, anchor (follow clip / fixed time), In/Out animation with duration, z-order |
| Image overlay | File, fit/scale, opacity, position, full-screen toggle, rounded corners, border, start/end, anchor, In/Out animation |
| Nothing selected | Project settings: name, course preset, output frame size/FPS policy, lecture fade-in/out durations, default join transition |

### 4.5 Timeline (bottom)
- **Tracks:** T1… (text overlays), I1… (image overlays), V1 (lecture parts, sequential), A1 (lecture audio with waveform). Track headers: name, lock, hide/mute, height toggle. Add-track button for extra overlay tracks.
- **Trims:** trimmed edges are drawn as hatched regions at each part's start and end. Dragging a part's edge adjusts the trim; a tooltip shows the new value and the reason/evidence. "Show trimmed" toggle collapses or expands them.
- **Joins:** shown as a small diamond/block between parts with transition type and duration; drag the block's edge to change duration; double-click to edit.
- **Overlay clips:** coloured blocks with label and in/out animation ramps drawn at their ends; drag to move, edge-drag to change duration.
- **Ruler:** timecode ruler with markers (recording markers, review items, user markers), playhead, and in/out range.
- **Tools:** select (V), blade/split (B or S at playhead), ripple delete, snapping (N), zoom slider and pinch/⌘-scroll, zoom to fit (Shift+Z).
- **Performance:** virtualized rendering (canvas or windowed DOM) so a 3-hour lecture stays smooth; thumbnails/waveforms load progressively.

## 5. Key interactions and states
- **Import flow:** drop parts → files probed (progress per file) → order confirmed (auto by number, banner if ambiguous) → edge analysis runs in background → trims appear as Review items and hatched regions → user approves (or bulk-approves safe trims) → timeline shows the joined lecture with default fades and crossfades.
- **Empty states:** helpful prompts ("Drop your lecture parts to start").
- **Errors:** actionable messages ("This file has no audio track — trims cannot be detected; the part is kept whole").
- **Autosave:** "Saved" indicator in the top bar; crash recovery prompt on reopen.
- **Undo/redo** covers every edit, including a single trim, transition change or overlay move.
- **Long jobs** never block the UI; progress is shown in the job drawer and on the affected part.

## 6. Export dialog
| Section | Options |
|---|---|
| Preset | Saved export presets (e.g. "YouTube 1080p", "Archive high quality") + "Save as preset" |
| Video | Resolution: Original / 1080p / 720p / custom (aspect preserved). Frame rate: Same as source / 30 / 60. Codec: H.264 (default); HEVC optional when supported. Quality: High / Balanced / Small file (maps to CRF/bitrate) or custom bitrate. Encoder: Hardware (Apple VideoToolbox) / Software (x264), with fallback |
| Audio | AAC, bitrate 128/192/256 kbps, sample rate 48 kHz; Normalize loudness (P1, disabled until built) |
| Range | Whole lecture / In–out range / Selected parts |
| Extras | Write cut report (JSON + readable summary); captions (P1, disabled) |
| Output | Destination folder, file name (default from project name), overwrite protection (never overwrites sources; asks before overwriting other files) |
| Summary | Estimated duration, estimated file size, free disk space check |
| Progress | Progress bar with stage (rendering / validating), elapsed and remaining time estimate, Cancel; on success: Reveal in Finder, Play; on failure: error, log, Retry |

## 7. Settings
| Section | Settings |
|---|---|
| General | Theme (dark/light), UI scale, language of UI (English; Hindi later), autosave interval, recent-projects count |
| Editing defaults | Lecture fade-in/out duration (default 1.0 s), join transition type and duration (default crossfade 0.4 s), default overlay font, snapping on/off |
| Auto trim | Lead-in padding (default 0.4 s), tail padding (default 0.8 s), minimum speech run to count as start (default 0.3 s), silence threshold offset above noise floor (advanced), teaching audio track rule |
| Course presets | Create/edit/duplicate presets: teaching audio track, layout (webcam position), trim settings, transitions, export preset, intro/outro clips (P1) |
| Export defaults | Default export preset and destination folder |
| Tools | FFmpeg/FFprobe path, detected version and status check; hardware encoder availability test |
| Storage | Cache location, cache size, clear cache (with confirmation; never touches sources) |
| Keyboard shortcuts | List and rebind |
| Privacy & AI | Telemetry off (fixed default); AI providers disabled in Build 1 |
| About | Version, licences of bundled components |

## 8. Keyboard shortcuts (defaults)
Creator decision (Dec 2026): defaults follow **Camtasia for Mac** (TechSmith "Camtasia Editor Shortcuts" page) so existing muscle memory works. The single source of truth is `src/lib/shortcuts.ts`; tooltips, the ⌘/ shortcut sheet and Settings → Keyboard shortcuts all read from it. Only shortcuts for features that exist are bound.

- **Playback:** Space play/pause · ⌃⌥Space return playhead · K stop · , / . step one frame (also ←/→) · K+J / K+L frame step, ⇧K+J / ⇧K+L half second · ⌃, / ⌃. previous/next clip (also ↑/↓) · ⌘↩ / ⇧⌘↩ start/end (also Home/End).
- **Editing:** ⌘T split at playhead (also S) · ⇧⌘T split all · ⌫ delete · ⌘⌫ ripple delete · ⌘X/⌘C/⌘V/⌘D cut/copy/paste/duplicate overlay · ⌘Z / ⇧⌘Z · ⇧⌘A deselect · ⇧T add last used transition · ⇧N add annotation · ⇧⌘; snapping.
- **Timeline view:** ⇧⌘= / ⇧⌘− zoom · ⇧⌘0 zoom to fit · ⇧⌘9 zoom to max · ⇧⌘8 zoom to selection.
- **Panels:** ⌘1 tools panel · ⌘2 properties · ⌘3 timeline · B media · R / N library and annotations (Overlays) · T / A transitions and animations.
- **Project:** ⌘I import · ⌘N new · ⌘. home · ⌘S (autosaved; confirms) · ⌘E export · ⌘, settings · ⇧⌘F full screen.
- **Extras (not in Camtasia):** I/O set in/out, X clear, ⇧←/→ one second, V select, C blade, ⌘/ or ? shortcut sheet.
- Not bound yet (feature not built): markers (⇧M), audio silence (⌥S), J/L shuttle speeds, rebinding.

## 9. Build 1 UI scope
Built and working in Build 1: Home, editor layout, Media tab, Transitions tab (lecture fades + join crossfade/dip/cut), Review tab for trims, preview in program and source modes, inspector for parts/joins/text/image overlays, timeline with all track types, trims, joins, overlays and animations (fade, slide, scale), Export dialog (H.264/AAC, resolution, quality, encoder choice, destination, progress/cancel), Settings (General, Editing defaults, Auto trim, Export defaults, Tools, Storage, Shortcuts list).
Visible but disabled with "later build" tooltip: Qualified Auto mode, shapes/arrows, captions, loudness normalization, intro/outro clips, AI features, typewriter animation if not ready.

## 10. Preview/export parity rule
The preview uses the same normalized overlay coordinates, font files, animation curves and transition timings as the render. Where the live preview can only approximate (e.g. crossfade between two decoders), the render is authoritative, and a golden test compares preview and exported frames at fixed timestamps within the PRD tolerance.
