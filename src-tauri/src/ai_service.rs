//! AI orchestration: consent and key checks, per-run cost cap, usage log,
//! content generation and the review-only fumble pass. Only transcript text is
//! sent; cloud providers require explicit consent in Settings.

use crate::ai::tasks::{self, ChapterIn, ContentPack};
use crate::ai::{self, AiConfig, AiReply, AiRequest, keys};
use crate::db::{self, Suggestion};
use crate::error::{AppError, AppResult};
use crate::service::{self, Snapshot};
use crate::settings::AiSettings;
use crate::state::{self, AppState, JobCtx};
use crate::timeline::{self, Op};
use crate::transcribe::Transcript;
use crate::transcribe::captions::CueStyle;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AiStatus {
    pub provider: String,
    pub model: String,
    pub cloud: bool,
    pub has_key: bool,
    pub consent: bool,
    pub ready: bool,
    pub message: String,
    /// False when the cost estimate uses a conservative placeholder price.
    pub price_known: bool,
    pub price_in_per_mtok: f64,
    pub price_out_per_mtok: f64,
    pub spent_usd: f64,
    pub input_tokens: i64,
    pub output_tokens: i64,
}

fn model_for(a: &AiSettings) -> String {
    match (a.provider.as_str(), a.model.trim()) {
        ("anthropic", "") => ai::DEFAULT_ANTHROPIC_MODEL.into(),
        (_, m) => m.to_string(),
    }
}

pub fn status(state: &AppState) -> AppResult<AiStatus> {
    let c = state.conn()?;
    let a = db::get_settings(&c)?.ai;
    let (input_tokens, output_tokens, spent_usd) = db::ai_usage_totals(&c)?;
    drop(c);
    let model = model_for(&a);
    let cloud = ai::is_cloud(&a.provider);
    let has_key = cloud && keys::has(&a.provider);
    let (pi, po, price_known) = ai::price_per_mtok(&a.provider, &model);
    let message = match () {
        _ if a.provider == "none" => "AI is off. Choose a provider to enable AI features.".to_string(),
        _ if model.is_empty() => "Enter the model name to use.".into(),
        _ if cloud && !has_key => format!("Add your {} API key.", a.provider),
        _ if cloud && !a.allow_cloud => "Allow sending transcript text to this provider to continue.".into(),
        _ if cloud => format!(
            "Ready — transcript text (never audio or video) goes to {}; each run stops at ${:.2}.",
            a.provider, a.max_cost_usd
        ),
        _ => "Ready — runs on this computer; nothing leaves it.".into(),
    };
    let ready = a.provider != "none" && !model.is_empty() && (!cloud || (has_key && a.allow_cloud));
    Ok(AiStatus {
        provider: a.provider,
        model,
        cloud,
        has_key,
        consent: a.allow_cloud,
        ready,
        message,
        price_known,
        price_in_per_mtok: pi,
        price_out_per_mtok: po,
        spent_usd,
        input_tokens,
        output_tokens,
    })
}

/// Resolves the provider configuration, enforcing consent and key presence.
fn config(state: &AppState) -> AppResult<(AiConfig, AiSettings)> {
    let a = db::get_settings(&*state.conn()?)?.ai;
    let st = status(state)?;
    if !st.ready {
        return Err(AppError::Invalid(st.message));
    }
    let key = if st.cloud { keys::get(&a.provider)? } else { None };
    Ok((
        AiConfig {
            provider: a.provider.clone(),
            model: st.model,
            base_url: a.base_url.clone(),
            timeout_secs: a.timeout_secs,
            key,
        },
        a,
    ))
}

/// One run's budget: every call is pre-checked against the cap with a worst-case estimate.
struct Run<'a> {
    state: &'a AppState,
    cfg: AiConfig,
    cap_usd: f64,
    spent_usd: f64,
    project_id: Option<String>,
    purpose: &'static str,
}

impl Run<'_> {
    async fn call(&mut self, req: &AiRequest, cancel: &(dyn Fn() -> bool + Sync)) -> AppResult<AiReply> {
        let est = ai::estimate_cost_usd(&self.cfg.provider, &self.cfg.model, req);
        if self.spent_usd + est > self.cap_usd {
            return Err(AppError::Invalid(format!(
                "Stopped before sending: the next request could cost up to ${est:.2}, which would pass this run's ${:.2} limit (spent ${:.2}). Raise the limit in Settings → AI or use a cheaper model.",
                self.cap_usd, self.spent_usd
            )));
        }
        let r = ai::call(&self.cfg, req, cancel).await;
        let c = self.state.conn()?;
        match &r {
            Ok(reply) => {
                let cost = ai::cost_usd(&self.cfg.provider, &reply.model, reply.input_tokens, reply.output_tokens);
                self.spent_usd += cost;
                db::insert_ai_usage(
                    &c,
                    self.project_id.as_deref(),
                    &self.cfg.provider,
                    &reply.model,
                    self.purpose,
                    reply.input_tokens,
                    reply.output_tokens,
                    Some(cost),
                    None,
                )?;
            }
            Err(AppError::Cancelled) => {}
            Err(e) => {
                db::insert_ai_usage(
                    &c,
                    self.project_id.as_deref(),
                    &self.cfg.provider,
                    &self.cfg.model,
                    self.purpose,
                    0,
                    0,
                    None,
                    Some(&e.to_string()),
                )?;
            }
        }
        r
    }
}

/// Sends a tiny request to check the key, model and network.
pub async fn test_connection(app: &AppHandle) -> AppResult<String> {
    let state = app.state::<AppState>();
    let (cfg, a) = config(&state)?;
    let mut run = Run {
        state: &state,
        cfg,
        cap_usd: a.max_cost_usd,
        spent_usd: 0.0,
        project_id: None,
        purpose: "test",
    };
    let req = AiRequest {
        system: "Connection test.".into(),
        user: "Reply with the JSON object {\"ok\": true}.".into(),
        schema: serde_json::json!({"type":"object","additionalProperties":false,"required":["ok"],"properties":{"ok":{"type":"boolean"}}}),
        schema_name: "connection_test",
        max_tokens: 2000,
    };
    let r = run.call(&req, &|| false).await?;
    if r.value.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        return Err(AppError::ToolFailed("The model answered, but not in the expected format".into()));
    }
    Ok(format!(
        "Connected to {} ({}): {} in / {} out tokens",
        run.cfg.provider, r.model, r.input_tokens, r.output_tokens
    ))
}

/// Installed local Ollama models (localhost only).
pub async fn ollama_models(state: &AppState) -> AppResult<Vec<String>> {
    let base = db::get_settings(&*state.conn()?)?.ai.base_url;
    let v: serde_json::Value = ai::client(10)?
        .get(format!("{}/api/tags", base.trim_end_matches('/')))
        .send()
        .await
        .map_err(|_| AppError::ToolFailed(format!("Ollama is not running at {base}")))?
        .json()
        .await
        .map_err(|_| AppError::ToolFailed("Unexpected reply from Ollama".into()))?;
    Ok(v.get("models")
        .and_then(|m| m.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(|n| ai::clip(n, 100)))
                .collect()
        })
        .unwrap_or_default())
}

// ---------------- jobs ----------------

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct AiReady {
    project_id: String,
    task: String,
    message: String,
}

pub(crate) fn ai_lock() -> &'static tokio::sync::Mutex<()> {
    static L: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    L.get_or_init(|| tokio::sync::Mutex::new(()))
}

/// `task`: "content" (titles, description, tags, summary, outcomes, quiz, chapter titles)
/// or "fumbles" (review-only AI cut suggestions).
pub fn start(app: &AppHandle, state: &AppState, project_id: &str, task: &str) -> AppResult<String> {
    if !matches!(task, "content" | "fumbles") {
        return Err(AppError::Invalid("Unknown AI task".into()));
    }
    config(state)?; // fail fast on consent / key / model
    if db::list_transcripts(&*state.conn()?, project_id)?.is_empty() {
        return Err(AppError::Invalid("Transcribe the parts first (Transcript tab)".into()));
    }
    let ctx = state::start_job(app, state, Some(project_id), "ai")?;
    let id = ctx.id();
    let (app2, pid, task) = (app.clone(), project_id.to_string(), task.to_string());
    tauri::async_runtime::spawn(async move {
        let _g = ai_lock().lock().await;
        let st = app2.state::<AppState>();
        let r = match task.as_str() {
            "content" => run_content(&st, &pid, &ctx).await,
            _ => run_fumbles(&st, &pid, &ctx).await,
        };
        let msg = match &r {
            Ok(m) => m.clone(),
            Err(e) => e.to_string(),
        };
        let _ = app2.emit(
            "ai_ready",
            AiReady {
                project_id: pid.clone(),
                task: task.clone(),
                message: msg,
            },
        );
        state::finish_job(&st, &ctx, &r.map(|_| None));
    });
    Ok(id)
}

fn new_run<'a>(state: &'a AppState, project_id: &str, purpose: &'static str) -> AppResult<Run<'a>> {
    let (cfg, a) = config(state)?;
    Ok(Run {
        state,
        cfg,
        cap_usd: a.max_cost_usd,
        spent_usd: 0.0,
        project_id: Some(project_id.into()),
        purpose,
    })
}

/// Chars of transcript per request: small local models have small contexts.
fn chunk_chars(provider: &str) -> usize {
    if provider == "ollama" { 24_000 } else { 300_000 }
}

/// Transcript lines of the edited lecture (cut words are excluded).
fn timeline_cues(state: &AppState, project_id: &str) -> AppResult<Vec<crate::transcribe::captions::Cue>> {
    let style = CueStyle {
        max_chars: 400,
        max_us: 30_000_000,
        per_word: false,
    };
    crate::speech::cues(state, project_id, &style)
}

fn line_text(c: &crate::transcribe::captions::Cue) -> String {
    format!("[{}] {}", tasks::stamp(c.start_us), c.text.replace('\n', " "))
}

/// Topic chapters: the AI names line numbers; times and source anchors come
/// from our cues and the layout. Lines are chunked so every number stays visible.
async fn find_topics(
    state: &AppState,
    project_id: &str,
    run: &mut Run<'_>,
    cues: &[crate::transcribe::captions::Cue],
    name: &str,
    ctx: &JobCtx,
    progress: (f64, f64),
) -> AppResult<Vec<tasks::TopicChapter>> {
    let cancel = || ctx.cancelled();
    let numbered: Vec<String> = cues.iter().enumerate().map(|(i, c)| format!("L{i} {}", line_text(c))).collect();
    // Chunk boundaries by line index.
    let max = chunk_chars(&run.cfg.provider);
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
    let (mut start, mut len) = (0usize, 0usize);
    for (i, l) in numbered.iter().enumerate() {
        if i > start && len + l.len() + 1 > max {
            ranges.push(start..i);
            start = i;
            len = 0;
        }
        len += l.len() + 1;
    }
    if start < numbered.len() {
        ranges.push(start..numbered.len());
    }
    let layout = service::snapshot(state, project_id)?.layout;
    let mut found = Vec::new();
    for (k, r) in ranges.iter().enumerate() {
        ctx.progress(
            state,
            &format!("Finding topics ({} of {})", k + 1, ranges.len()),
            Some(progress.0 + (progress.1 - progress.0) * k as f64 / ranges.len() as f64),
        );
        let text: String = numbered[r.clone()].iter().map(|l| format!("{l}\n")).collect();
        let reply = run
            .call(&tasks::topics_request(name, &text, k + 1, ranges.len(), r.start), &cancel)
            .await?;
        for (line, title) in tasks::parse_topics(&reply.value, r.clone()) {
            let out = cues[line].start_us;
            let Some((pi, src)) = timeline::layout::output_to_source(&layout, out) else {
                continue;
            };
            found.push(tasks::TopicChapter {
                id: format!("t{}", uuid::Uuid::new_v4().simple()),
                asset_id: layout.parts[pi].asset_id.clone(),
                source_us: src,
                start_us: out,
                title,
            });
        }
    }
    // Topics are the only chapters (part names are not used): the lecture must
    // open with one. If the AI did not name line 0, its first topic moves there.
    found.sort_by_key(|t| t.start_us);
    if let (Some(first), Some(c0)) = (found.first_mut(), cues.first())
        && first.start_us > c0.start_us
        && let Some((pi, src)) = timeline::layout::output_to_source(&layout, c0.start_us)
    {
        first.start_us = c0.start_us;
        first.asset_id = layout.parts[pi].asset_id.clone();
        first.source_us = src;
    }
    Ok(tasks::space_topics(found, &[]))
}

pub(crate) async fn run_content(state: &AppState, project_id: &str, ctx: &JobCtx) -> AppResult<String> {
    let mut run = new_run(state, project_id, "content")?;
    let cancel = || ctx.cancelled();
    ctx.progress(state, "Preparing transcript", Some(0.02));
    let cues = timeline_cues(state, project_id)?;
    if cues.is_empty() {
        return Err(AppError::Invalid("No transcribed speech on the timeline".into()));
    }
    let lines: Vec<String> = cues.iter().map(line_text).collect();
    let name = db::project_summary(&*state.conn()?, project_id)?.name;
    let topics = find_topics(state, project_id, &mut run, &cues, &name, ctx, (0.03, 0.3)).await?;
    let chunks = tasks::chunk_lines(&lines, chunk_chars(&run.cfg.provider));
    let text = if chunks.len() == 1 {
        chunks[0].clone()
    } else {
        // Long lecture for this model: summarise sections first, then write from the notes.
        let mut notes = Vec::new();
        for (i, ch) in chunks.iter().enumerate() {
            ctx.progress(
                state,
                &format!("Reading section {} of {}", i + 1, chunks.len()),
                Some(0.3 + 0.4 * i as f64 / chunks.len() as f64),
            );
            let r = run.call(&tasks::notes_request(i + 1, chunks.len(), ch), &cancel).await?;
            notes.extend(tasks::parse_notes(&r.value));
        }
        format!("(Section notes of a long lecture)\n{}", notes.join("\n"))
    };
    let chapters = service::chapters(state, project_id)?.set.chapters;
    let ch_in: Vec<ChapterIn> = chapters
        .iter()
        .map(|c| ChapterIn {
            key: c.key.clone(),
            start_us: c.start_us,
            title: c.title.clone(),
        })
        .collect();
    let keys: HashSet<String> = chapters.iter().map(|c| c.key.clone()).collect();
    ctx.progress(state, "Writing titles, description and quiz", Some(0.7));
    let r = run.call(&tasks::content_request(&name, &text, &ch_in), &cancel).await?;
    let mut pack = tasks::parse_content(&r.value, &keys);
    pack.topics = topics;
    pack.provider = run.cfg.provider.clone();
    pack.model = r.model.clone();
    pack.generated_at = db::now();
    db::save_ai_content(
        &*state.conn()?,
        project_id,
        &serde_json::to_value(&pack)?,
        &pack.provider,
        &pack.model,
    )?;
    Ok(format!(
        "Content ready ({} titles, {} topic chapters, {} quiz questions); cost about ${:.3}",
        pack.titles.len(),
        pack.topics.len(),
        pack.quiz.len(),
        run.spent_usd
    ))
}

pub(crate) async fn run_fumbles(state: &AppState, project_id: &str, ctx: &JobCtx) -> AppResult<String> {
    let mut run = new_run(state, project_id, "fumbles")?;
    let cancel = || ctx.cancelled();
    let transcripts: Vec<Transcript> = db::list_transcripts(&*state.conn()?, project_id)?;
    let seg_window = if run.cfg.provider == "ollama" { 60 } else { 300 };
    let jobs: Vec<(usize, std::ops::Range<usize>)> = transcripts
        .iter()
        .enumerate()
        .flat_map(|(ti, t)| tasks::windows(t.segments.len(), seg_window, 6).into_iter().map(move |w| (ti, w)))
        .collect();
    let mut found: HashMap<usize, Vec<tasks::AiCut>> = HashMap::new();
    let mut dropped = 0;
    for (k, (ti, w)) in jobs.iter().enumerate() {
        ctx.progress(
            state,
            &format!("Reviewing {} of {}", k + 1, jobs.len()),
            Some(k as f64 / jobs.len().max(1) as f64),
        );
        let t = &transcripts[*ti];
        let lines = tasks::segment_lines(t, w.clone());
        if lines.is_empty() {
            continue;
        }
        let r = run
            .call(&tasks::fumble_request(&format!("{}\n", lines.join("\n"))), &cancel)
            .await?;
        let (cuts, d) = tasks::map_fumbles(t, &r.value);
        dropped += d;
        let list = found.entry(*ti).or_default();
        for c in cuts {
            if !list.iter().any(|x| x.start_us < c.end_us && c.start_us < x.end_us) {
                list.push(c);
            }
        }
    }
    let c = state.conn()?;
    let resolved: HashSet<Vec<String>> = db::list_suggestions(&c, project_id)?
        .into_iter()
        .filter(|s| s.kind == "ai_cut" && s.status != "pending")
        .map(|s| crate::speech::evidence_ids(&s))
        .collect();
    let mut total = 0;
    for (ti, t) in transcripts.iter().enumerate() {
        let items: Vec<Suggestion> = found
            .remove(&ti)
            .unwrap_or_default()
            .into_iter()
            .filter(|cut| !resolved.contains(&cut.word_ids))
            .map(|cut| Suggestion {
                id: uuid::Uuid::new_v4().to_string(),
                asset_id: t.asset_id.clone(),
                kind: "ai_cut".into(),
                start_us: cut.start_us,
                end_us: cut.end_us,
                reason: format!(
                    "AI ({}): {}",
                    run.cfg.provider,
                    if cut.reason.is_empty() { "possible fumble" } else { &cut.reason }
                ),
                evidence: serde_json::json!({
                    "wordIds": cut.word_ids,
                    "removedText": cut.removed_text,
                    "provider": run.cfg.provider,
                    "model": run.cfg.model,
                    "version": tasks::TASKS_VERSION,
                }),
                needs_review: true,
                status: "pending".into(),
                created_at: db::now(),
            })
            .collect();
        total += items.len();
        db::replace_suggestions_of(&c, project_id, &t.asset_id, db::AI_KINDS, &items, tasks::TASKS_VERSION)?;
    }
    Ok(format!(
        "{total} possible fumble(s) to review{}; cost about ${:.3}",
        if dropped > 0 {
            format!(" ({dropped} AI proposal(s) did not match the transcript and were ignored)")
        } else {
            String::new()
        },
        run.spent_usd
    ))
}

// ---------------- content editing ----------------

pub fn content(state: &AppState, project_id: &str) -> AppResult<Option<ContentPack>> {
    Ok(db::get_ai_content(&*state.conn()?, project_id)?.and_then(|v| serde_json::from_value(v).ok()))
}

/// Saves the creator's edits (re-sanitised exactly like a provider reply).
pub fn save_content(state: &AppState, project_id: &str, pack: &ContentPack) -> AppResult<ContentPack> {
    let keys: HashSet<String> = service::chapters(state, project_id)?
        .set
        .chapters
        .into_iter()
        .map(|c| c.key)
        .collect();
    let mut clean = tasks::parse_content(&serde_json::to_value(pack)?, &keys);
    clean.provider = ai::clip(&pack.provider, 40);
    clean.model = ai::clip(&pack.model, 100);
    clean.generated_at = ai::clip(&pack.generated_at, 40);
    db::save_ai_content(
        &*state.conn()?,
        project_id,
        &serde_json::to_value(&clean)?,
        &clean.provider,
        &clean.model,
    )?;
    Ok(clean)
}

/// Applies the AI topic chapters and chapter titles as one undoable revision.
pub fn apply_chapter_titles(state: &AppState, project_id: &str, expected_seq: i64) -> AppResult<Snapshot> {
    let pack = content(state, project_id)?.ok_or_else(|| AppError::NotFound("Generate content first".into()))?;
    let keys: HashSet<String> = service::chapters(state, project_id)?
        .set
        .chapters
        .into_iter()
        .map(|c| c.key)
        .collect();
    let mut ops: Vec<Op> = Vec::new();
    {
        let c = state.conn()?;
        let h = db::head(&c, project_id)?;
        // Topic marks for parts still on the timeline (others were deleted since).
        let marks: Vec<timeline::ChapterMark> = pack
            .topics
            .iter()
            .filter(|t| {
                h.timeline
                    .parts
                    .iter()
                    .any(|p| p.asset_id == t.asset_id && t.source_us < p.asset_duration_us)
            })
            .map(|t| timeline::ChapterMark {
                id: t.id.clone(),
                asset_id: t.asset_id.clone(),
                source_us: t.source_us,
                title: t.title.clone(),
            })
            .collect();
        if !marks.is_empty() {
            ops.push(Op::SetChapterMarks { marks });
        }
    }
    ops.extend(pack.chapters.iter().filter(|c| keys.contains(&c.key)).map(|c| Op::SetChapterTitle {
        key: c.key.clone(),
        title: c.title.clone(),
    }));
    if ops.is_empty() {
        return Err(AppError::Invalid("No AI chapters match the current timeline".into()));
    }
    {
        let c = state.conn()?;
        let h = db::head(&c, project_id)?;
        if h.seq != expected_seq {
            return Err(AppError::StaleRevision);
        }
        let op = Op::Batch {
            label: format!("Apply AI chapters ({} topic, {} title)", pack.topics.len(), pack.chapters.len()),
            ops,
        };
        let next = timeline::apply(&h.timeline, &op)?;
        db::commit(&c, project_id, h.seq, &next, &op, "user")?;
    }
    service::snapshot(state, project_id)
}
