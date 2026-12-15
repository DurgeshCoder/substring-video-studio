# Continue and Complete the Existing AI-Powered Desktop Video Editor

## 1. Your Role

Act as a senior software architect, desktop application developer, AI engineer, video processing engineer, and UI/UX designer with extensive experience in:

- Tauri
- Rust
- React and TypeScript
- FFmpeg and FFprobe
- Python
- Artificial intelligence and LLM integration
- Audio and video processing
- Computer vision
- Non-linear video editing
- Desktop application performance optimization
- Production-grade software architecture

Your responsibility is to continue developing my partially implemented application into a complete, reliable, professional AI-powered desktop video editor. Treat this as a brownfield project, not a greenfield build. The full feature specification below describes the desired final product, not a list of tasks to implement from scratch.

Do not simply generate sample code, mock implementations, or architectural suggestions. Implement the features directly inside the existing project.

## 2. Existing Project Context

The existing application already contains automatic silence detection and removal and several additional features implemented during previous development sessions. The exact current feature inventory is intentionally unspecified: discover it from the repository, existing tests, runtime behavior, and project documentation. Do not assume that silence removal is the only completed feature or that any later phase is untouched.

The application must evolve into a full-fledged desktop video editor supporting both manual editing and AI-powered automated editing.

The primary use cases include:

- Educational course recordings
- Programming tutorials
- YouTube videos
- Screen recordings
- Talking-head videos
- Podcasts
- Online lectures
- Long-form content

The application must efficiently handle videos ranging from a few minutes to multiple hours.

The primary languages are Hindi, English, and Hinglish, including technical programming terminology.

Accuracy, reliability, video quality, and user control are more important than aggressive automation.

## 3. Mandatory Existing Codebase Audit and Feature Reconciliation

Before changing code, inspect the current repository and reconcile every requirement in Sections 4–37 with its actual implementation status. This audit governs all subsequent instructions and takes precedence over any wording that says “implement,” “create,” or “add.”

### 3.1 Inspect the existing project

- Read existing AGENTS.md, README, architecture documents, feature trackers, plans, changelogs, and configuration files. Follow applicable repository instructions.
- Inspect Git status, relevant recent commits and diffs, including uncommitted and untracked user work. Do not reset, stash, overwrite, or discard user changes.
- Identify the actual frontend, backend, IPC/API contracts, dependencies, persistence, media processing, rendering, timeline, AI providers, jobs, security, and platform targets.
- Locate existing implementations, tests, fixtures, disabled features, feature flags, migrations, duplicate modules, placeholders, and unfinished integrations.
- Run available baseline build, lint, type-check, and test commands. Record commands, outcomes, and pre-existing failures. Smoke-test the application and representative workflows when the environment supports it.
- Treat documentation and file names as leads, not proof that a feature works. Do not assume a feature is absent merely because it has a different name or location.

### 3.2 Build an evidence-based feature inventory

Break each requirement into independently verifiable capabilities. For example, a timeline may support split and trim while ripple delete or undo remains missing. For each capability, record:

- Stable requirement ID and original specification section.
- Current status and evidence: relevant source paths, symbols, tests, and runtime results.
- Frontend, backend, persistence, preview, and export integration status where applicable.
- Existing limitations, missing behavior, dependencies, and risk.
- Recommended action, acceptance criteria, and priority.

Use these statuses and corresponding actions:

| Status | Meaning | Required action |
| --- | --- | --- |
| VERIFIED_COMPLETE | Existing implementation satisfies applicable acceptance criteria and has been verified | PRESERVE; skip reimplementation |
| IMPLEMENTED_UNVERIFIED | Implementation exists but verification is insufficient | VERIFY; add targeted tests if needed |
| PARTIALLY_IMPLEMENTED | Some required behavior exists | COMPLETE only the missing portions |
| BROKEN | Existing behavior fails or produces incorrect results | FIX the smallest relevant area and add regression tests |
| NOT_IMPLEMENTED | No reusable implementation found after inspection | IMPLEMENT using established architecture |
| NEEDS_REFACTORING | Evidence shows a material correctness, security, maintainability, or performance problem | REFACTOR only the necessary scope with regression coverage |
| BLOCKED | Verification or completion requires unavailable credentials, assets, hardware, or dependencies | DOCUMENT blocker; continue independent work |
| NOT_APPLICABLE | Requirement genuinely does not apply to the supported configuration | DOCUMENT justification; do not silently drop product requirements |

Keep verification evidence separate from implementation claims. A passing unit test alone is not proof of end-to-end functionality. Do not label untested functionality VERIFIED_COMPLETE.

### 3.3 Reconcile existing progress documentation

Create or update `CODEBASE_ANALYSIS.md`, `FEATURE_STATUS.md`, and `PROJECT_PLAN.md` without erasing prior useful findings or history. If equivalent documentation already exists, reuse it or link to it rather than creating conflicting sources of truth.

Maintain a requirement-level matrix with columns: ID, capability, status, evidence, action, dependencies, priority, acceptance criteria, and verification result. Record the audit date and repository revision where available.

Identify features already working, gaps, integration defects, technical debt, reusable components, and potential breaking changes. Produce a dependency-aware backlog containing only unfinished, broken, or unverified work. Reconcile earlier completed phases instead of restarting them automatically.

### 3.4 Preservation rules

- Reuse existing services, components, commands, models, database schemas, and rendering paths wherever appropriate.
- Preserve established UI behavior, keyboard shortcuts, project compatibility, settings, APIs, and user data.
- Do not introduce parallel implementations of existing capabilities, duplicate databases, competing timeline models, or redundant AI pipelines.
- If an existing implementation meets the requirement using a different technology, keep it. Suggested technologies are options, not mandatory replacements.
- Make only justified, scoped changes; record the reason and migration plan for any unavoidable breaking change.
- Establish regression coverage before risky refactoring. Do not modify original media or delete existing project data.

After the audit, immediately continue with the highest-priority actionable gap. Do not stop at documentation or wait for approval unless a genuinely blocking or destructive decision requires it.

## Global Interpretation of the Remaining Specification

Sections 4–37 define target acceptance criteria. Every feature and sub-feature below must first pass through the audit and action matrix in Section 3. Preserve verified implementations, verify unverified ones, extend partial ones, repair broken ones, and implement missing ones only. Do not interpret a heading or imperative as authorization to rebuild working code. Where architecture already differs from the suggested stack, prefer compatibility and incremental integration unless evidence justifies migration.

## 4. Product Vision

Build a professional AI video editor combining:

- Traditional non-linear video editing
- AI-powered automatic editing
- Intelligent audio processing
- Context-aware screen recording editing
- Automatic subtitle generation
- AI-generated visual enhancements
- Professional rendering and exporting
- Batch video processing

The user should be able to import a raw recording, select an editing preset, generate AI editing suggestions, review the changes, perform additional manual editing, and export a professional video.

The application must support manual editing independently of AI services.

## 5. Core Video Editing Features

Implement a complete non-linear editing engine.

### Media Management

- Import multiple video files.
- Import audio files.
- Import images and graphics.
- Import subtitle files.
- Drag-and-drop media import.
- Media library with thumbnails.
- Media metadata inspection using FFprobe.
- Search and filter imported media.
- Missing media detection and relinking.
- Proxy media generation.
- Media duplication and organization.

### Multi-Track Timeline

Implement a professional timeline supporting:

- Multiple video tracks
- Multiple audio tracks
- Text tracks
- Subtitle tracks
- Overlay tracks
- Image tracks
- Drag-and-drop clip placement
- Clip selection and multi-selection
- Timeline zoom
- Horizontal scrolling
- Playhead navigation
- Frame stepping
- Timeline scrubbing
- Timeline snapping
- Markers
- In and out points
- Track locking
- Track visibility
- Track muting
- Track solo
- Track reordering
- Ripple editing
- Undo and redo

The timeline must remain responsive for multi-hour videos containing thousands of editing operations.

Use virtualization, caching, and efficient rendering where appropriate.

### Manual Editing Tools

Implement:

- Trim
- Split
- Cut
- Delete
- Ripple delete
- Copy and paste
- Duplicate
- Join clips
- Reorder clips
- Move clips between tracks
- Crop
- Resize
- Rotate
- Flip
- Opacity adjustment
- Position adjustment
- Speed control
- Freeze frame
- Reverse playback effect
- Picture-in-picture
- Video transformations
- Keyframe-based animation

Support non-destructive editing for all operations.

### Transitions and Effects

Implement:

- Fade in
- Fade out
- Cross dissolve
- Slide transitions
- Zoom transitions
- Blur
- Background blur
- Brightness
- Contrast
- Saturation
- Basic color correction
- LUT support where compatible
- Vignette
- Configurable transition duration

Avoid unnecessary effects in educational editing presets.

## 6. Intelligent Silence Detection

Preserve and improve the existing silence detection system.

Do not remove working silence detection functionality.

Support:

- Configurable silence threshold
- Minimum silence duration
- Silence padding
- Adaptive noise floor
- Voice activity detection
- Audio waveform analysis
- Speech boundary detection
- Configurable natural pauses
- Silence preview
- Selective silence removal
- Silence shortening instead of complete removal

Integrate a reliable VAD engine such as Silero VAD if compatible with the existing architecture.

Do not classify all low-volume audio as silence.

Combine audio analysis with screen activity, transcription, and contextual information.

## 7. AI Speech-to-Text Engine

Implement a modular transcription subsystem.

Support local transcription using Faster Whisper or another suitable local speech recognition engine.

Support optional cloud transcription providers through a provider abstraction.

Required functionality:

- Hindi transcription
- English transcription
- Hinglish transcription
- Automatic language detection
- Word-level timestamps
- Segment-level timestamps
- Technical vocabulary prompts
- Transcription caching
- Progress reporting
- Cancellation
- Retry support
- Configurable model selection
- CPU and GPU execution
- Hardware capability detection
- Optional speaker identification
- Subtitle generation

Preserve technical terms such as Java, Spring Boot, BeanFactory, ApplicationContext, Kubernetes, PostgreSQL, and programming identifiers.

Store the transcript independently of the rendered video.

Every transcript segment and word must have a stable identifier.

Never rely exclusively on LLM-generated timestamps.

## 8. AI Fumble and Retake Detection

Implement an intelligent speech editing engine capable of identifying:

- Verbal mistakes
- Abandoned sentences
- Incomplete sentences
- Repeated introductions
- Accidental repetitions
- Incorrect takes followed by corrected takes
- Stuttering
- Unnecessary filler sounds
- Long hesitations
- Explicit recording correction instructions
- Accidental off-topic speech
- Unnecessary recording setup conversations

Example:

Original:

“Spring Boot ek programming language hai... sorry... Spring Boot ek framework hai.”

Expected result:

“Spring Boot ek framework hai.”

The engine must understand the difference between accidental repetition and intentional repetition used for teaching.

Never remove an important technical explanation solely because it is repetitive.

### Detection Pipeline

Implement a hybrid approach combining:

- Speech transcription
- Voice activity detection
- Repetition detection
- Text similarity
- Semantic similarity
- Explicit retake indicators
- Contextual analysis using LLMs
- Audio boundary validation
- Screen activity validation

Process long transcripts using overlapping context windows.

Deduplicate suggestions produced by overlapping windows.

Use stable segment IDs and word IDs in AI responses.

The LLM must return validated structured data rather than arbitrary editing commands.

Example:

```json
{
  "suggestionId": "suggestion-001",
  "type": "REMOVE",
  "category": "FUMBLE",
  "segmentIds": ["segment-12"],
  "wordIds": ["word-112", "word-113"],
  "reason": "Incorrect take followed by a corrected explanation",
  "confidence": 0.96,
  "requiresReview": true
}
```

Resolve actual timestamps from stored transcription data.

Do not treat LLM confidence as a calibrated probability.

Implement evidence-based safety rules before automatically accepting any suggestion.

### Fumble Review Interface

Provide:

- Original transcript
- Highlighted removable words
- Proposed edit
- Reason for removal
- Confidence indicator
- Before and after preview
- Accept
- Reject
- Adjust boundaries
- Accept selected suggestions
- Reject selected suggestions
- Restore removed content

## 9. Intelligent Screen Activity Detection

This feature is mandatory for educational and programming videos.

A silent portion must not be removed if the educator is:

- Writing code
- Reading code
- Typing commands
- Demonstrating software
- Navigating an IDE
- Drawing diagrams
- Showing important output
- Explaining through mouse movements
- Presenting slides
- Performing an important visual demonstration

Implement a screen analysis pipeline using suitable computer vision techniques.

Include:

- Frame difference analysis
- Region-of-interest detection
- Structural similarity
- Scene change detection
- Optical flow where useful
- OCR-based text comparison
- Code editor activity detection
- Terminal activity detection
- Slide change detection
- Cursor movement detection where feasible
- Loading screen detection
- Static frame detection
- Webcam region exclusion
- Configurable analysis regions

Ignore irrelevant changes caused by:

- Cursor blinking
- Clock updates
- Minor webcam movement
- Small background animations
- Non-essential notifications

Detecting no movement does not automatically mean the scene is unimportant.

Use transcript context and surrounding visual activity to protect important static content.

### Editing Decision Rules

- Speech detected: preserve by default.
- Silent and typing detected: preserve.
- Silent and meaningful visual change detected: preserve.
- Silent and static educational content: preserve or review.
- Silent and loading screen: suggest shortening or speeding up.
- Silent and no meaningful activity: eligible for removal.
- Conflicting signals: require review.

Do not destroy valuable educational content.

## 10. AI-Powered Audio Editing

Implement professional audio editing functionality.

Support:

- Audio waveform visualization
- Volume adjustment
- Audio normalization
- Loudness normalization
- Noise reduction
- Background noise detection
- High-pass and low-pass filters
- Equalizer presets
- Compressor
- Limiter
- Audio fade in and fade out
- Audio extraction
- Audio replacement
- Audio mixing
- Background music
- Music ducking during speech
- Stereo and mono conversion
- Audio and video synchronization
- Clipping detection
- Optional de-essing
- Optional echo reduction

Use FFmpeg filters and suitable local audio processing libraries.

Provide configurable loudness presets for YouTube, courses, and podcasts.

Avoid overly aggressive voice processing that makes the educator sound unnatural.

## 11. AI Subtitle and Caption Editor

Implement:

- Automatic subtitle generation
- Word-level captions
- Sentence-level captions
- Subtitle timeline
- Manual subtitle editing
- Subtitle synchronization
- Subtitle search
- Subtitle splitting and merging
- Subtitle translation through optional providers
- Custom fonts
- Font size
- Text color
- Background color
- Text outline
- Subtitle positioning
- Animated captions
- Highlighted current word
- SRT export
- VTT export
- ASS export
- Burned-in subtitles
- Optional separate subtitle tracks

Support both Devanagari and Latin scripts.

Allow Hinglish subtitles to be displayed using Latin script when requested.

Ensure correct font shaping and Unicode rendering.

## 12. Transcript-Based Video Editing

Implement transcript-based editing similar to document editing.

The user should be able to:

- Read the complete video transcript.
- Click text to seek to the corresponding video position.
- Select words or sentences.
- Remove selected text from the edited video.
- Restore deleted transcript content.
- Search spoken words.
- Find repeated phrases.
- Identify filler words.
- Highlight AI-detected mistakes.
- Correct transcription errors without modifying video content.

Distinguish between correcting transcript text and deleting the associated video segment.

Keep the original transcript and edited timeline synchronized.

## 13. Automatic Text Overlays

Implement AI-generated contextual text overlays.

The AI should identify:

- Important concepts
- Technical definitions
- Key terminology
- Common mistakes
- Interview questions
- Chapter introductions
- Important commands
- Best practices
- Warnings
- Summary points

Create reusable overlay templates:

- Key concept card
- Definition card
- Important note
- Warning card
- Interview question
- Code command highlight
- Chapter title
- Lower third
- Subscribe animation
- Call to action
- Summary card

Overlay properties must include:

- Start time
- Duration
- Position
- Font
- Font size
- Colors
- Background
- Animation
- Opacity
- Layer ordering

Prevent overlays from covering important code, terminals, slides, or other educational content.

Validate AI-generated text against the actual transcript and context.

Never introduce fabricated technical claims.

## 14. AI Visual and B-Roll Generation

Implement an optional visual enhancement pipeline.

The AI should identify places where visual explanations can improve understanding.

Support:

- User-provided images
- Local media library
- Architecture diagrams
- Flowcharts
- Concept illustrations
- Comparison cards
- Charts based on verified data
- AI-generated images through optional providers
- Optional licensed stock media integrations
- Picture-in-picture visual explanations

Use deterministic diagram generation with suitable tools such as Mermaid, SVG, or Graphviz where appropriate.

Do not depend on generative images for technical diagrams when precise rendering is possible.

AI-generated visuals must be editable, replaceable, and removable.

Track asset provenance and licensing information.

Require review for externally sourced or AI-generated visuals by default.

## 15. Automatic Zoom and Screen Focus

Implement context-aware zooming and highlighting.

Support:

- Zoom into code regions
- Zoom into terminal output
- Zoom into presentation details
- Highlight important screen regions
- Cursor-following effects where reliable
- Smooth zoom in and zoom out
- Configurable zoom intensity
- Configurable animation duration
- Manual focus area selection
- Bounding box highlights
- Spotlight effects

Combine transcript context, OCR, screen analysis, and optional vision models.

Do not insert unnecessary zooms.

Do not crop essential code or reduce readability.

Make automatic zoom optional and configurable.

## 16. AI Chapter and Content Generation

Analyze the complete lecture and generate:

- Video chapters
- Chapter timestamps
- Chapter titles
- Video title suggestions
- YouTube description
- Video tags
- Lecture summary
- Key learning outcomes
- Revision notes
- Important questions
- Optional quiz suggestions

Generate chapter timestamps using the final edited timeline, not the original recording timeline.

Provide editable results and export options.

Keep content-generation features independent of the core video rendering engine.

## 17. AI Editing Presets

Implement configurable editing presets.

### Course Lecture Mode

- Remove unnecessary silence.
- Detect fumbles and retakes.
- Protect coding demonstrations.
- Preserve natural pauses.
- Normalize voice.
- Generate chapters.
- Avoid excessive animations.

### YouTube Tutorial Mode

- Remove unnecessary pauses.
- Detect repeated takes.
- Add contextual text overlays.
- Apply selective zoom.
- Improve audio.
- Generate captions.

### Talking-Head Mode

- Remove unnecessary gaps.
- Detect filler words.
- Suggest jump cuts.
- Normalize audio.
- Generate captions.
- Suggest B-roll.

### Podcast Mode

- Preserve conversational flow.
- Remove excessive silence.
- Support multiple speakers.
- Normalize speaker volumes.
- Generate subtitles.

### Shorts and Reels Mode

- Support vertical video.
- Generate animated captions.
- Suggest engaging segments.
- Support intelligent reframing.
- Provide manual crop adjustments.

### Custom Mode

Allow the user to individually configure every editing feature.

Provide conservative, balanced, and aggressive editing profiles.

Default to a conservative or balanced editing policy.

Never enable irreversible editing.

## 18. Central Edit Decision List

Inspect the existing timeline/project state and Edit Decision List (EDL), if present. Reuse or extend the existing canonical editing model; do not introduce a second competing source of truth. If no suitable model exists, implement a central, versioned editing model with an EDL or derived render plan as appropriate.

All editing engines must generate structured operations rather than independently rendering or modifying the source video.

Support operation types such as:

- CUT
- TRIM
- SPLIT
- KEEP
- SPEED
- OVERLAY
- ZOOM
- CROP
- TRANSITION
- AUDIO_EFFECT
- SUBTITLE
- INSERT_MEDIA
- TRANSFORM
- KEYFRAME

Every operation should contain:

- Unique ID
- Project ID
- Source media ID
- Track ID
- Clip ID where applicable
- Operation type
- Source range
- Timeline range where applicable
- Parameters
- Origin
- Status
- Reason
- Evidence references
- Creation timestamp
- Version

Maintain an explicit distinction between source-media timestamps and edited-timeline timestamps.

Implement deterministic time mapping between the two.

Handle:

- Overlapping operations
- Duplicate operations
- Conflicting operations
- Protected ranges
- Playback speed changes
- Inserted clips
- Deleted segments
- Multiple media files
- Timeline offsets
- Source-to-timeline mapping
- Timeline-to-source mapping

Protected ranges must take precedence over unsafe automatic cut suggestions.

Use an appropriate integer-based time representation or rational timebase to prevent cumulative floating-point timing errors.

## 19. Non-Destructive Editing

Original source files must never be modified.

All changes must be represented as project state, timeline operations, and editing metadata.

Support:

- Undo and redo
- Project snapshots
- Autosave
- Crash recovery
- Manual save
- Reopen existing projects
- Restore original clips
- Project duplication
- Edit history
- Versioned project format
- Schema migrations
- Missing media recovery

Do not physically cut or re-encode the video after every editing operation.

Generate the final rendered output from the original media and validated editing operations.

## 20. Video Rendering and Export Engine

Use FFmpeg or the existing compatible rendering backend.

Implement a deterministic rendering pipeline.

Support:

- MP4 export
- MKV export
- WebM export where compatible
- Audio-only export
- Subtitle export
- 720p
- 1080p
- 1440p
- 4K
- Original source resolution
- Configurable frame rate
- Configurable bitrate
- CRF-based quality settings
- H.264
- H.265 where supported
- Hardware acceleration where available
- Audio codec selection
- Aspect ratio presets
- Rendering progress
- Estimated remaining time
- Cancellation
- Retry
- Export queue
- Export presets

Detect available hardware encoders instead of assuming support.

Avoid unnecessary intermediate encoding.

Use stream copying only when compatible with exact edit boundaries and requested operations.

Ensure accurate audio-video synchronization.

Handle variable frame rate recordings correctly.

Never report an export as successful until the output has been validated.

Use FFprobe and appropriate media checks to validate:

- Output duration
- Audio stream availability
- Video stream availability
- Resolution
- Frame rate
- File integrity
- Expected timeline duration

## 21. Professional Desktop User Interface

Design a modern, clean, professional desktop video editor.

Use the existing frontend framework and design system wherever possible.

The primary workspace should contain:

- Top toolbar
- Media library
- AI editing panel
- Video preview
- Properties inspector
- Transcript editor
- Multi-track timeline
- Audio waveform
- Export controls
- Background task status

Provide separate workspace modes:

- Media
- Edit
- AI Edit
- Transcript
- Audio
- Captions
- Effects
- Export

The AI Edit workspace should provide:

- Analyze video button
- Editing preset selector
- Individual AI feature toggles
- Estimated processing scope
- Analysis progress
- Suggested changes
- Category filters
- Before and after comparison
- Accept or reject controls
- Apply safe suggestions
- Restore original state

Support:

- Dark mode
- Light mode if compatible
- Keyboard shortcuts
- Accessible controls
- Resizable panels
- Tooltips
- Context menus
- Loading states
- Empty states
- Error states
- Drag-and-drop interactions
- Responsive desktop layouts

Do not implement buttons that have no actual functionality.

## 22. AI Provider Architecture

Implement a provider-independent AI architecture.

Potential providers include:

- OpenAI
- Google Gemini
- Anthropic
- Ollama
- Other compatible local or cloud providers

Create suitable abstractions for:

- TranscriptionProvider
- LlmProvider
- VisionProvider
- EmbeddingProvider
- ImageGenerationProvider
- TranslationProvider

Adapt naming conventions to the existing project.

Support:

- Configurable model selection
- API key management
- Secure credential storage
- Connection testing
- Structured output validation
- Request retries
- Timeout handling
- Rate-limit handling
- Cancellation
- Token usage tracking
- Estimated cost tracking
- Response caching
- Provider fallback when explicitly configured
- Local-only mode

Keep credentials out of source code, logs, frontend bundles, and project files.

Use operating-system credential storage where appropriate.

Treat transcripts, OCR results, filenames, and generated content as untrusted data.

Never execute arbitrary commands returned by AI models.

Never upload video, audio, frames, or transcripts to external providers without clear user consent.

## 23. Local-First Processing

Prefer local processing for:

- Silence detection
- Audio extraction
- Voice activity detection
- Basic transcription
- Waveform generation
- Thumbnail generation
- Screen activity detection
- OCR where feasible
- Video editing
- Video preview
- Final rendering

Use cloud AI primarily for optional semantic reasoning, advanced visual analysis, and optional content generation.

Avoid sending complete multi-hour videos to cloud providers unnecessarily.

Implement configurable resource usage limits.

Local-only mode must clearly identify which features are available without cloud services.

## 24. Background Job Processing

Long-running operations must never block the main application UI.

Implement persistent or recoverable background jobs for:

- Media import
- Metadata extraction
- Proxy generation
- Audio extraction
- Transcription
- Silence detection
- Screen analysis
- Fumble detection
- AI analysis
- Subtitle generation
- Asset generation
- Video rendering
- Batch processing

Each job should support appropriate states:

- QUEUED
- RUNNING
- PAUSED where supported
- COMPLETED
- FAILED
- CANCELLED

Provide:

- Progress percentage where measurable
- Current processing stage
- Error details
- Retry functionality
- Cancellation
- Resource limits
- Job dependencies
- Checkpointing
- Recovery after application restart

Make operations idempotent wherever possible.

Do not fake progress percentages.

## 25. AI Editing Pipeline

Implement an orchestrated pipeline with the following stages:

1. Import media.
2. Validate media.
3. Extract metadata.
4. Generate proxies when needed.
5. Generate audio waveform.
6. Extract audio.
7. Perform voice activity detection.
8. Transcribe speech.
9. Detect silence candidates.
10. Analyze screen activity.
11. Detect protected educational ranges.
12. Detect fumbles and retakes.
13. Detect filler words.
14. Analyze contextual editing opportunities.
15. Generate optional overlays.
16. Generate optional zoom suggestions.
17. Generate optional visual suggestions.
18. Merge all suggestions.
19. Resolve conflicts.
20. Validate editing boundaries.
21. Calculate edited timeline.
22. Present suggestions for review.
23. Apply approved changes.
24. Generate subtitles and chapters using the updated timeline.
25. Render the final output.
26. Validate the rendered media.

Allow users to independently execute individual pipeline stages.

Reuse cached results when source content and analysis settings have not changed.

Use bounded concurrency to avoid overwhelming the CPU, GPU, memory, or disk.

## 26. Accuracy and Safety Requirements

Accuracy is a mandatory product requirement.

The application must minimize false-positive cuts.

Implement a multi-stage validation system.

Before automatically applying an edit, verify:

- Valid source media reference
- Valid timestamps
- Valid operation parameters
- Speech boundaries
- No clipped words
- No protected coding ranges
- No important visual demonstrations
- No conflicts with approved operations
- No unintended removal of technical explanations

Implement confidence categories:

- Safe candidate
- Needs review
- High-risk candidate
- Rejected by validation

The classification must be based on available evidence and validation rules, not just model confidence.

Make uncertain operations reviewable.

Preserve the ability to restore every removed section.

Never automatically remove educational content when evidence is ambiguous.

## 27. AI Feedback and Personalization

Allow the editor to learn user editing preferences without requiring model training initially.

Record:

- Accepted suggestions
- Rejected suggestions
- Adjusted cut boundaries
- Preferred silence durations
- Preferred editing intensity
- Preferred overlay templates
- Preferred caption styles
- Common retake phrases
- Frequently used technical terminology

Use this feedback to improve future suggestions through configurable rules, examples, retrieval, and prompt context.

Do not claim that the model has been trained unless actual training has occurred.

Allow users to reset personalization data.

## 28. Batch Video Processing

Support multiple recorded lectures in one batch.

Required features:

- Add multiple files
- Choose editing preset
- Configure individual or shared settings
- Run analysis for selected files
- Review suggestions per video
- Batch apply validated operations
- Batch export
- Export naming templates
- Configurable output directory
- Queue management
- Pause and resume where supported
- Retry failed jobs
- Per-file progress
- Overall batch progress

One failed video must not invalidate the entire batch.

## 29. Data Persistence

Inspect the existing persistence architecture first.

If no suitable persistence layer exists, evaluate SQLite for local project metadata.

Persist:

- Projects
- Media assets
- Tracks
- Timeline clips
- Edit operations
- Transcript segments
- Transcript words
- AI suggestions
- Protected ranges
- Subtitle tracks
- Background jobs
- Render jobs
- Editing presets
- User preferences
- Feedback
- AI usage records
- Project snapshots

Keep large media files outside the database.

Store references, metadata, hashes, and cache locations instead.

Implement database migrations and transactional updates.

## 30. Performance Optimization

The application must support long recordings efficiently.

Implement:

- Streaming file processing
- Chunk-based analysis
- Lazy media loading
- Thumbnail caching
- Waveform caching
- Transcript caching
- Proxy-based preview
- Incremental analysis
- Configurable frame sampling
- Timeline virtualization
- Memory-efficient processing
- Bounded worker concurrency
- Hardware acceleration where supported
- Temporary file cleanup
- Cache size management
- Resource monitoring

Never load an entire multi-hour video into memory.

Avoid duplicate analysis and unnecessary encoding.

Profile actual performance before making optimization claims.

## 31. Security and Privacy

Implement:

- Secure API credential storage
- Safe filesystem permissions
- Restricted desktop IPC interfaces
- Input validation
- Path validation
- Safe subprocess argument construction
- No shell command injection
- Media file validation
- Dependency security checks
- Sensitive log redaction
- Explicit cloud processing consent
- Configurable data retention
- Temporary file cleanup
- Local project deletion

If using Tauri, inspect and minimize capabilities and permissions.

Use process argument arrays instead of concatenating untrusted FFmpeg command strings.

Ensure generated AI content cannot directly trigger arbitrary system commands.

## 32. Testing Requirements

Implement automated tests for:

- Silence detection
- Speech boundary detection
- Fumble detection
- Retake detection
- Intentional repetition preservation
- Protected coding ranges
- Screen activity detection
- Timeline operations
- Source-to-timeline mapping
- Timeline-to-source mapping
- Overlapping edit resolution
- Playback speed mapping
- Subtitle synchronization
- Chapter synchronization
- Undo and redo
- Database migrations
- Job cancellation
- Crash recovery
- Provider failures
- Rendering
- Export validation
- Audio-video synchronization

Create integration tests using representative media fixtures.

Include test cases containing:

- Hindi speech
- English speech
- Hinglish speech
- Programming terminology
- Silent typing
- Static code explanations
- Repeated sentences
- Incorrect takes
- Background noise
- Long pauses
- Multiple speakers
- Variable frame rate recordings

Create an evaluation dataset of manually labelled editing decisions.

Measure:

- Cut precision
- Cut recall
- False-positive cut rate
- Missed fumble rate
- Protected range violation rate
- Word clipping rate
- Audio-video synchronization error
- Rendering performance
- Analysis processing time
- Peak memory consumption

Prioritize high cut precision over aggressive removal.

Do not invent benchmark results.

Document actual measured results.

## 33. Project Documentation

Reconcile and update existing documentation first. Create the following files only where equivalent documentation does not already exist; otherwise retain and update the established equivalents:

```text
README.md
AGENTS.md
CODEBASE_ANALYSIS.md
PRODUCT_REQUIREMENTS.md
ARCHITECTURE.md
DATABASE_DESIGN.md
PROJECT_PLAN.md
FEATURE_STATUS.md
AI_EDITING_PIPELINE.md
AI_PROVIDER_GUIDE.md
TIMELINE_ENGINE.md
RENDERING_ENGINE.md
TESTING_STRATEGY.md
PERFORMANCE_GUIDE.md
SECURITY.md
CHANGELOG.md
```

Document:

- Existing architecture
- Proposed architectural changes
- Implementation decisions
- Dependencies
- Setup instructions
- Development commands
- Build commands
- Testing instructions
- Configuration
- Known limitations
- Supported platforms
- Pending features
- Actual implementation status

Keep documentation synchronized with the implemented code.

## 34. Implementation Phases

Treat the phases below as capability groups, not a mandatory restart sequence. Mark each individual task with its audited status. Skip VERIFIED_COMPLETE tasks, verify unverified tasks, and select actionable gaps according to dependencies and risk. Multiple phases may already be complete or partially implemented. Prioritize correctness and integration of the existing workflow before optional enhancements.

### Phase 0: Repository Analysis

- Inspect existing project.
- Run existing tests.
- Build the current application.
- Identify existing functionality.
- Document architecture.
- Establish baseline behavior.
- Prepare implementation plan.

### Phase 1: Editing Foundation

- Non-destructive editing model
- Central Edit Decision List
- Project persistence
- Background job infrastructure
- Media library
- Timeline improvements
- Undo and redo
- Reliable preview

### Phase 2: AI Speech Editing

- Transcription engine
- Word-level timestamps
- Transcript editor
- Fumble detection
- Retake detection
- Repetition detection
- Filler word detection
- AI suggestion review

### Phase 3: Intelligent Screen Editing

- Frame analysis
- OCR integration
- Coding activity detection
- Protected educational ranges
- Context-aware silence removal
- Safe cut validation

### Phase 4: Professional Manual Editing

- Multi-track editing
- Audio editing
- Clip transformations
- Transitions
- Effects
- Keyframes
- Subtitle tracks

### Phase 5: AI Visual Editing

- Automatic overlays
- Context-aware zoom
- Diagram generation
- Visual suggestions
- B-roll support
- Chapter generation

### Phase 6: Production Rendering

- Rendering optimization
- Hardware acceleration
- Export presets
- Export validation
- Batch processing
- Proxy workflows

### Phase 7: Production Readiness

- Security hardening
- Performance profiling
- Automated testing
- Recovery mechanisms
- Cross-platform packaging
- Documentation
- Final regression testing

Each phase must produce working, testable functionality.

Do not leave the application in a permanently broken intermediate state.

## 35. Definition of Done

A feature is complete only when:

- Actual implementation exists.
- It is integrated with the existing application.
- Required UI functionality works.
- Backend processing works.
- Data persistence works where applicable.
- Error handling is implemented.
- Cancellation works where applicable.
- Tests are added and executed.
- Existing features continue to work.
- Documentation is updated.
- Known limitations are explicitly documented.

Mock responses, placeholder buttons, TODO-only implementations, and hardcoded demonstration results do not qualify as completed features.

## 36. Mandatory Agent Execution Instructions

### Execution loop for every session

1. Read repository instructions, existing progress files, current working tree, and relevant recent changes.
2. Reconcile prior status records against source and verification evidence. Never trust stale completion labels blindly.
3. Run or refresh the relevant baseline checks. Identify the highest-priority unfinished or unverified capability whose prerequisites are satisfied.
4. Inspect the existing implementation and integration points before making changes.
5. Choose the appropriate action from Section 3: preserve, verify, complete, fix, implement, or narrowly refactor.
6. Make the smallest coherent changes that satisfy acceptance criteria; reuse existing components and conventions.
7. Add or update focused tests, run relevant checks, and exercise the actual workflow when feasible. Compare results with baseline failures and avoid unrelated changes.
8. Verify that the feature participates correctly in preview, persistence, undo/redo, timeline mapping, and export wherever applicable.
9. Update FEATURE_STATUS.md, PROJECT_PLAN.md, and relevant existing documentation with evidence, changed files, test results, limitations, and next actionable task.
10. Continue to the next feasible gap rather than rebuilding a completed phase or stopping after planning.

### Mandatory constraints

- Do not recreate the project, replace its stack, rewrite existing UI, or reinstall dependencies unnecessarily.
- Do not duplicate working functionality under new module names or create placeholder implementations to satisfy a checklist.
- Preserve existing user changes; never run destructive Git commands or overwrite source media.
- Do not make unrelated style, formatting, or architectural changes.
- Do not require cloud API credentials for basic local editing development. Use appropriate test doubles only in tests; clearly mark real provider integration as unverified if credentials are unavailable.
- No invented test results, performance measurements, or claims of completion.
- Make reasonable reversible technical decisions independently. Document them. Ask only about genuine blockers, irreversible migrations, or major incompatible changes.
- Continue independent work when an optional dependency, hardware target, or provider is blocked.
- If execution limits prevent finishing the entire backlog, leave the application in a coherent state, persist the exact continuation point, and list remaining work. Do not claim future background execution.

### Required progress report

At the end of each execution, report:

- Features discovered and preserved without reimplementation.
- Existing features verified and verification evidence.
- Partial features completed and bugs fixed.
- New features implemented.
- Files changed and architectural decisions made.
- Tests/builds executed, actual results, and pre-existing failures.
- Blocked or unverified functionality and known limitations.
- Remaining prioritized tasks and the next exact implementation step.

## 37. Final Acceptance Workflow

Verify the following end-to-end workflow against the existing implementation first. Record which steps already pass, which fail, and which cannot be tested in the current environment. Implement or repair only the missing or failing steps, then rerun the workflow:

1. User imports a raw one-hour programming lecture.
2. Application extracts metadata and generates preview assets.
3. User selects Course Lecture AI editing mode.
4. Application transcribes Hindi-English speech.
5. Application detects unnecessary silence.
6. Application detects fumbles and repeated takes.
7. Application protects silent coding demonstrations.
8. Application generates validated editing suggestions.
9. User reviews uncertain changes.
10. User applies approved edits.
11. User performs additional manual timeline editing.
12. User optionally adds captions, transitions, overlays, and visual enhancements.
13. Application normalizes audio.
14. Application generates chapters.
15. User previews the complete edited video.
16. User exports a high-quality final video.
17. Application validates the exported video.
18. Original source media remains unchanged.

Begin with the current repository audit and requirement-level reconciliation now. Preserve verified existing features and continue actual implementation from the first dependency-ready gap. Do not restart from scratch or stop at an implementation proposal.