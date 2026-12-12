# Substring Video Studio — Database Design
Version 2.0 | **FINAL for Build 1** | SQLite, local single-user metadata | Companion to PRD v2.0

## 1. Persistence strategy
One application database under OS app-data directory. Project IDs isolate records. Original media remains on disk; no video blobs in SQLite. Proxies, waveforms, transcript artifacts and reports under managed project cache. Enable foreign_keys on every connection, WAL on local disk, busy_timeout, short transactions; one serialized writer. Use migrations in numbered SQL files, backup before migration, test recovery. UUID text IDs; UTC ISO timestamps; integer microseconds; JSON validated in Rust (and json_valid where available). Store OS-native paths losslessly via supported path representation; display path separate if necessary. API secrets in OS keychain, never DB. File identity uses size + content hash (full hash before qualification/export; fast preliminary fingerprint allowed for import only).

## 2. Logical ER model
```mermaid
erDiagram
 PROJECT ||--o{ MEDIA_ASSET : owns
 PROJECT ||--o{ EDIT_REVISION : versions
 EDIT_REVISION ||--o{ TRACK : contains
 TRACK ||--o{ CLIP : contains
 TRACK ||--o{ OVERLAY : contains
 MEDIA_ASSET ||--o{ CLIP : referenced
 MEDIA_ASSET ||--o{ PROTECTED_RANGE : protects
 MEDIA_ASSET ||--o{ MEDIA_STREAM : contains
 MEDIA_ASSET ||--o{ RECORDING_MARKER : marks
 MEDIA_ASSET ||--o{ LAYOUT_SEGMENT : laid_out
 PROJECT ||--o{ ANALYSIS_RUN : analyzes
 ANALYSIS_RUN ||--o{ SUGGESTION : proposes
 ANALYSIS_RUN ||--o{ TRANSCRIPT_SEGMENT : transcribes
 PROJECT ||--o{ JOB : queues
 JOB ||--o{ EXPORT_ARTIFACT : produces
 PROFILE ||--o{ QUALIFICATION : qualifies
 COURSE_PRESET ||--o{ PROJECT : templates
 EDIT_REVISION ||--o{ EDIT_OPERATION : records
 LABEL_SET ||--o{ LABEL : contains
 MEDIA_ASSET ||--o{ LABEL : labeled
 PROJECT ||--o{ BASELINE_SESSION : timed
```

## 3. Tables (minimum required columns)
All primary IDs TEXT unless specified. All required fields NOT NULL unless marked optional. Project-scoped foreign keys must enforce same project with composite unique keys/FKs or equivalent transactional validation; no cross-project references. Use CHECK constraints for enum/range values and service validation for cross-row invariants.

| Table | Columns and constraints |
|---|---|
| projects | id PK, name, head_revision_id optional, profile_id optional, course_preset_id optional FK + course_preset_version (snapshot at creation), settings_json, created_at, updated_at |
| course_presets | id PK, name, version, teaching_audio_rule_json (e.g. stream title/index), layout_json, analysis_profile_id FK, edge_trim_json (min speech run, lead-in/tail padding, de-click fade), fades_json (lecture fade-in/out durations; join transition type crossfade/dip/cut and duration, default subtle crossfade ~0.4 s), mid_lecture_silence_enabled bool default false, intro_asset_path optional, outro_asset_path optional, export_preset_id FK, created_at; unique(name,version); immutable once used, edits create a new version |
| media_assets | id PK, project_id FK, path, display_name, part_order >=0 (confirmed order), order_source (filename_numeric/user/creation_time), size_bytes >=0, sha256 optional until verified, mtime, duration_us >0, metadata_json, probe_version, status, created_at |
| media_streams | id PK, asset_id FK, stream_index >=0, kind (video/audio/subtitle/data), codec, title optional (e.g. OBS "Track1"), channels optional, sample_rate optional, fps_num/fps_den optional, keyframe_interval_us optional, is_teaching_audio bool (default from profile, user-editable); unique(asset_id,stream_index) |
| recording_markers | id PK, asset_id FK, time_us >=0, kind (chapter/retake/idle/user), label optional, origin (container_chapter/user), created_at; label is untrusted text, never instructions |
| layout_segments | id PK, asset_id FK, start_us >=0, end_us > start_us, region_kind (teaching/webcam/ignore), shape (rect/ellipse), rect_json (normalized 0–1 x,y,w,h), origin (detected/profile/user), confidence optional, detector_version optional; user/profile rows override detected rows for overlapping time |
| edit_revisions | id PK, project_id FK, parent_id optional self FK, sequence >=0, operations_json, state_hash, created_at, actor (user/system/agent) |
| edit_operations | id PK, revision_id FK, seq >=0, kind (trim_start/trim_end/cut/split/join/reorder/fade_in/fade_out/transition/overlay/…), origin (user/suggestion/auto), suggestion_id optional FK, asset_id optional FK, source_start_us/source_end_us optional, params_json, reverted_by_operation_id optional self FK; unique(revision_id,seq). Lets one automatic trim/cut be undone alone (a new revision with a revert operation) without re-analysis |
| overlay_templates | id PK, name, version, kind (title/lower_third/label/callout/image), style_json, default_content_json (may reference file-name title), builtin bool, created_at; unique(name,version). Library entries the user drags onto the timeline; never applied automatically |
| tracks | id PK, revision_id FK, logical_id, kind (primary_av/audio/image/text), sort_order, muted bool, locked bool; unique(revision_id,logical_id) |
| clips | id PK, track_id FK, logical_id, asset_id FK, source_in_us >=0, source_out_us > source_in_us, timeline_start_us >=0, speed_num >0, speed_den >0, audio_settings_json; unique(track_id,logical_id) |
| overlays | id PK, track_id FK, logical_id, kind (text/image/shape/caption), start_us >=0, end_us > start_us, anchor_mode, anchor_clip_id optional FK to snapshot clip, asset_id optional FK, style_json, content_json, z_order; anchor_clip required only for clip mode |
| protected_ranges | id PK, project_id FK, asset_id FK, start_us >=0, end_us > start_us, reason, origin, created_at, revoked_at optional; active protection independent of undo history |
| profiles | id PK, name, version, config_json, config_hash, created_at; immutable once used; unique(name,version) |
| analysis_runs | id PK, project_id FK, revision_id FK, profile_id FK, source_manifest_hash, detector_versions_json, status, started_at, finished_at optional |
| analysis_evidence | id PK, run_id FK, asset_id FK, stream_index optional, start_us, end_us, detector, detector_version, measurements_json, artifact_path optional; half-open positive range. Audio loudness evidence stores measured noise floor, speech level and the derived silence threshold, so suggestions can be explained and re-derived |
| suggestions | id PK, run_id FK, asset_id FK, revision_id FK, start_us, end_us, action (trim_start/trim_end/cut/retake_cut/protect/…), reason, evidence_json, score optional, qualification_id optional FK, status (pending/approved/rejected/applied/retained/stale), resolved_at optional |
| transcript_segments | id PK, run_id FK, asset_id FK, start_us, end_us, text, language, words_json optional, model_version, corrected_text optional |
| qualification | id PK, profile_id FK, action_class, platform_scope_json, detector_versions_json, dataset_hash, metrics_json, report_path, status (passed/failed/revoked), qualified_at, revoked_at optional |
| jobs | id PK, project_id FK, revision_id optional FK, batch_id optional FK, type, status, stage, progress optional [0,1], attempt >=0, checkpoint_json, error_json optional, cancellation_requested bool, output_path optional, created_at, updated_at |
| batches | id PK, manifest_json, status, created_at, updated_at |
| export_presets | id PK, name, version, config_json, created_at; unique(name,version) |
| export_artifacts | id PK, job_id FK, revision_id FK, path, sha256, duration_us, validation_json, cut_report_path, created_at |
| cache_entries | id PK, cache_key UNIQUE, project_id optional FK, path, size_bytes, version_json, last_used_at |
| app_settings | key TEXT PK (e.g. general.theme, editing.fade_in_ms, trim.lead_in_ms, export.default_preset_id, tools.ffmpeg_path), value_json, updated_at. Validated against a versioned settings schema in Rust; unknown keys rejected |
| usage_events | id PK, project_id FK, provider, model, input_tokens optional, output_tokens optional, estimated_cost_minor optional, currency, created_at |
| label_sets | id PK, name, version, annotator, split (calibration/held_out), guideline_version, created_at; immutable once used for qualification |
| labels | id PK, label_set_id FK, asset_sha256, asset_id optional FK, start_us, end_us > start_us, class (MUST_KEEP/SAFE_REMOVE/AMBIGUOUS), category (speech/coding/whiteboard/reading/loading/retake/dead_air/edge_silence/layout_change), adjudicated bool, note optional. Keyed by content hash so labels survive relinking |
| baseline_sessions | id PK, project_id optional FK, lecture_ref, mode (manual_reference/tool_assisted), active_minutes >0, tool, started_at, ended_at, note optional. Timed human editing effort for the >=80% reduction metric |
| feedback | id PK, project_id FK, suggestion_id optional FK, asset_id FK, start_us, end_us, label, note optional, created_at |

Build 1 migration set: projects, media_assets, media_streams, edit_revisions, edit_operations, tracks, clips, overlays, overlay_templates, protected_ranges, analysis_runs, analysis_evidence, suggestions, jobs, export_presets, export_artifacts, app_settings, course_presets, cache_entries. Tables for transcripts, qualification, labels, baselines, usage and batches arrive with their milestones.

## 4. Initial migration example (subset; not complete migration)
```sql
PRAGMA foreign_keys = ON;
CREATE TABLE projects (
 id TEXT PRIMARY KEY, name TEXT NOT NULL,
 head_revision_id TEXT REFERENCES edit_revisions(id),
 settings_json TEXT NOT NULL DEFAULT '{}',
 created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
CREATE TABLE edit_revisions (
 id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id),
 parent_id TEXT REFERENCES edit_revisions(id), sequence INTEGER NOT NULL CHECK(sequence>=0),
 operations_json TEXT NOT NULL, state_hash TEXT NOT NULL, actor TEXT NOT NULL,
 created_at TEXT NOT NULL, UNIQUE(project_id,sequence), UNIQUE(project_id,id)
);
CREATE TABLE media_assets (
 id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id),
 path TEXT NOT NULL, display_name TEXT NOT NULL, size_bytes INTEGER NOT NULL CHECK(size_bytes>=0),
 sha256 TEXT, mtime TEXT NOT NULL, duration_us INTEGER NOT NULL CHECK(duration_us>0),
 metadata_json TEXT NOT NULL, probe_version TEXT NOT NULL, status TEXT NOT NULL,
 created_at TEXT NOT NULL, UNIQUE(project_id,id)
);
CREATE TABLE protected_ranges (
 id TEXT PRIMARY KEY, project_id TEXT NOT NULL, asset_id TEXT NOT NULL,
 start_us INTEGER NOT NULL CHECK(start_us>=0), end_us INTEGER NOT NULL CHECK(end_us>start_us),
 reason TEXT NOT NULL, origin TEXT NOT NULL, created_at TEXT NOT NULL, revoked_at TEXT,
 FOREIGN KEY(project_id,asset_id) REFERENCES media_assets(project_id,id)
);
CREATE INDEX protected_lookup ON protected_ranges(asset_id,start_us,end_us) WHERE revoked_at IS NULL;
```
Extend this in M1 to match logical schema, including same-project head/parent references (composite deferred FKs or triggers); do not treat subset as full schema. Index revisions(project_id,sequence), assets(project_id), media_streams(asset_id), recording_markers(asset_id,time_us), layout_segments(asset_id,start_us), assets(project_id,part_order), edit_operations(revision_id,seq), edit_operations(suggestion_id), labels(label_set_id,asset_sha256,start_us), tracks(revision_id,sort_order), clips(track_id,timeline_start_us), suggestions(run_id,status,start_us), evidence(run_id,asset_id,start_us), transcript(run_id,asset_id,start_us), jobs(status,created_at), cache_entries(last_used_at). Index child FK columns where needed.

## 5. Transaction rules
Read current head, verify expected revision, source fingerprints and protection, derive new validated snapshot, write revision/tracks/clips/overlays and update head in a single transaction. On mismatch return STALE_REVISION; do not silently merge. Undo/redo moves head; keep branch history and explicit redo selection. Protection revocation is explicit audited action; undo cannot silently remove protection. A protected interval present in a source occurrence before an automatic edit must remain fully present after it. Manual override requires explicit removal of protection first. Jobs pin immutable revisions and manifests; output validated against currently applicable protections before finalization. Abort/replan if protection changes during render. Never hold DB transaction during FFmpeg or network calls. Persist stage checkpoint only after verifying artifact. Job state transitions queued → running → validating → succeeded, or failed/cancelled/interrupted; restart reconciles interrupted jobs. No success without validated artifact. Atomic rename and DB commit are not a single transaction: reconcile crash window using pending artifact manifest and checksum.

## 6. Example structured cut proposal
```json
{"asset_id":"a1","revision_id":"r7","source_start_us":15200000,"source_end_us":20400000,"action":"suggest_cut","reason":"quiet interval; intent uncertain","evidence_ids":["e1","e2"],"policy_version":"initial","status":"pending"}
```
Use actual IDs in implementation. Validate against asset duration, source identity, active protections, clip occurrence and policy; never infer permission from model output. Cut report includes original/retained ranges, output mapping, reason, rule/model/profile, approval or qualification, before/after duration and retained uncertainties.

## 7. Backup, privacy and tests
Use SQLite online backup/checkpoint-safe mechanism, not naive copy of active WAL database. Project export manifest includes DB snapshot and optional copied assets; missing assets relink by hash. Cache is disposable, never source. Delete project metadata only after confirmation; source paths never deleted. Logs redact secrets. Test migrations fresh/upgrade/rollback strategy, FK and cross-project constraints, stale writes, crash recovery, undo branch, duplicate source uses, protected intervals, VFR mapping, cache invalidation, cancellation, disk full and export reconciliation. Feedback changes a versioned profile only after calibration and requalification.
