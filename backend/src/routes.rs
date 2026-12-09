//! HTTP API (JSON, camelCase). Everything the UI shows comes from here and is stored in SQLite.
use crate::{
    agent::{Agent, Ctx},
    db::{self, now_ms, Db},
    engine,
    error::{AppError, AppResult},
    content::{self, Brief, Enricher},
    model::*,
    youtube::YouTube,
};
use axum::{
    extract::{Path, Query, State},
    routing::{get, post, put},
    Json, Router,
};
use futures::future::join_all;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, time::Duration};

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub agent: Agent,
    pub yt: YouTube,
    pub enricher: Enricher,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/bootstrap", get(bootstrap))
        .route("/users", get(list_users).post(create_user))
        .route("/users/:id", get(get_user).put(update_user).delete(delete_user))
        .route("/users/:id/skills/:sid", put(put_skill).delete(delete_skill))
        .route("/skills/custom", post(create_custom_skill))
        .route("/users/:id/goal", put(put_goal))
        .route("/users/:id/goal/targets/:sid", put(put_target).delete(delete_target))
        .route("/users/:id/goal/pace", put(put_pace))
        .route("/users/:id/goal/reset", post(reset_goal))
        .route("/users/:id/goal/preview", post(preview_goal))
        .route("/users/:id/goal-options", get(goal_options))
        .route("/users/:id/gaps", get(get_gaps))
        .route("/users/:id/plan", get(get_plan))
        .route("/users/:id/steps/:step/toggle", post(toggle_step))
        .route("/users/:id/whatif", post(whatif_preview))
        .route("/users/:id/whatif/apply", post(whatif_apply))
        .route("/users/:id/weekly-hours", get(weekly_hours))
        .route("/users/:id/recommendations", get(recommendations))
        .route("/content/status", get(content_status))
        .route("/content/enrich", post(content_enrich))
        .route("/team/matrix", get(team_matrix))
        .route("/agent/interpret-goal", post(agent_interpret))
        .route("/agent/explain-skill", post(agent_explain))
        .route("/agent/chat", post(agent_chat))
        .route("/admin/reset", post(admin_reset))
        .with_state(state)
}

/* ───────── helpers ───────── */
async fn load(st: &AppState, id: &str) -> AppResult<(Catalog, User)> {
    let cat = db::load_catalog(&st.db).await?;
    let u = db::load_user(&st.db, id).await?.ok_or_else(|| AppError::NotFound(format!("user {id} not found")))?;
    Ok((cat, u))
}
fn need_goal(u: &User) -> AppResult<&Goal> { u.goal.as_ref().ok_or_else(|| AppError::BadRequest("this person has no goal yet".into())) }
fn bad<T>(m: impl Into<String>) -> AppResult<T> { Err(AppError::BadRequest(m.into())) }

fn goal_json(g: &Goal) -> Value { serde_json::to_value(g).unwrap_or(Value::Null) }

fn user_view(c: &Catalog, u: &User, now: i64) -> Value {
    let plan = engine::plan(c, u, now);
    let gaps = engine::gaps(c, u);
    let mut skills: Vec<Value> = u.skills.iter().map(|(&id, s)| {
        let chain: Vec<String> = c.chain(id).iter().map(|x| x.name.clone()).collect();
        json!({"id": id, "name": c.name(id), "level": s.level, "years": s.years, "custom": engine::is_custom(id), "parents": chain[..chain.len().saturating_sub(1)]})
    }).collect();
    skills.sort_by(|a, b| b["level"].as_i64().cmp(&a["level"].as_i64()).then_with(|| a["name"].as_str().cmp(&b["name"].as_str())));
    json!({
        "id": u.id, "name": u.name, "roleId": u.role_id, "roleTitle": u.role_id.as_deref().and_then(|r| c.goal(r)).map(|g| g.title.clone()),
        "years": u.years, "skills": skills, "goal": u.goal.as_ref().map(goal_json), "done": u.done, "changes": u.changes,
        "stats": {"skillCount": u.skills.len(), "pct": if u.goal.is_some() { plan.pct } else { 0 }, "todoCount": plan.todo_count, "doneCount": plan.done_count,
            "gapCount": gaps.iter().filter(|g| g.delta > 0).count(), "remaining": plan.remaining, "weeks": plan.weeks},
    })
}
fn user_summary(c: &Catalog, u: &User, now: i64) -> Value {
    let v = user_view(c, u, now);
    json!({"id": v["id"], "name": v["name"], "roleId": v["roleId"], "roleTitle": v["roleTitle"], "years": v["years"], "goalTitle": u.goal.as_ref().map(|g| &g.title),
        "direction": u.goal.as_ref().map(|g| &g.direction), "stats": v["stats"]})
}
async fn persist(st: &AppState, c: &Catalog, u: &User, diff: Option<engine::Diff>) -> AppResult<Json<Value>> {
    let now = now_ms();
    db::save_user(&st.db, u, now).await?;
    Ok(Json(json!({"diff": diff, "user": user_view(c, u, now)})))
}
fn check_skill(c: &Catalog, id: i64) -> AppResult<()> {
    if c.skills.contains_key(&id) { Ok(()) } else { Err(AppError::NotFound(format!("skill {id} not found"))) }
}

/* ───────── meta ───────── */
async fn health(State(st): State<AppState>) -> AppResult<Json<Value>> {
    sqlx::query("SELECT 1").execute(&st.db).await?;
    Ok(Json(json!({"status": "ok", "db": "ok", "ai": {"configured": st.agent.cfg.configured(), "provider": st.agent.cfg.provider, "model": st.agent.cfg.model}})))
}

async fn bootstrap(State(st): State<AppState>) -> AppResult<Json<Value>> {
    let cat = db::load_catalog(&st.db).await?;
    let mut config = serde_json::Map::new();
    for k in ["tracks", "levels", "moods", "phases", "directions"] { config.insert(k.into(), db::config_value(&st.db, k).await?); }
    Ok(Json(json!({
        "skills": cat.skills.values().collect::<Vec<_>>(), "goals": cat.goals, "config": config,
        "ai": {"configured": st.agent.cfg.configured(), "provider": st.agent.cfg.provider, "model": st.agent.cfg.model},
    })))
}

/* ───────── users ───────── */
async fn list_users(State(st): State<AppState>) -> AppResult<Json<Value>> {
    let cat = db::load_catalog(&st.db).await?;
    let now = now_ms();
    let mut out = vec![];
    for id in db::list_user_ids(&st.db).await? { if let Some(u) = db::load_user(&st.db, &id).await? { out.push(user_summary(&cat, &u, now)); } }
    Ok(Json(json!(out)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewUser { name: String, role_id: Option<String>, years: Option<i64>, seed_skills: Option<bool> }

fn clean_name(n: &str) -> AppResult<String> {
    let n: String = n.split_whitespace().collect::<Vec<_>>().join(" ");
    if n.is_empty() || n.chars().count() > 80 { return bad("name must be 1–80 characters"); }
    Ok(n)
}
fn check_role(c: &Catalog, r: &Option<String>) -> AppResult<Option<String>> {
    match r.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(r) if c.goal(r).map_or(false, |g| g.kind == "role") => Ok(Some(r.to_string())),
        Some(r) => bad(format!("unknown role '{r}'")),
    }
}

async fn create_user(State(st): State<AppState>, Json(b): Json<NewUser>) -> AppResult<Json<Value>> {
    let cat = db::load_catalog(&st.db).await?;
    let id = format!("u-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
    let u = engine::new_user(&cat, id, clean_name(&b.name)?, check_role(&cat, &b.role_id)?, b.years.unwrap_or(0).clamp(0, 60), b.seed_skills.unwrap_or(false));
    persist(&st, &cat, &u, None).await
}
async fn get_user(State(st): State<AppState>, Path(id): Path<String>) -> AppResult<Json<Value>> {
    let (c, u) = load(&st, &id).await?;
    Ok(Json(user_view(&c, &u, now_ms())))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PatchUser { name: Option<String>, role_id: Option<String>, years: Option<i64> }
async fn update_user(State(st): State<AppState>, Path(id): Path<String>, Json(b): Json<PatchUser>) -> AppResult<Json<Value>> {
    let (c, mut u) = load(&st, &id).await?;
    if let Some(n) = &b.name { u.name = clean_name(n)?; }
    if b.role_id.is_some() { u.role_id = check_role(&c, &b.role_id)?; }
    if let Some(y) = b.years { u.years = y.clamp(0, 60); }
    persist(&st, &c, &u, None).await
}
async fn delete_user(State(st): State<AppState>, Path(id): Path<String>) -> AppResult<Json<Value>> {
    if db::list_user_ids(&st.db).await?.len() < 2 { return bad("at least one person must remain"); }
    if !db::delete_user(&st.db, &id).await? { return Err(AppError::NotFound(format!("user {id} not found"))); }
    Ok(Json(json!({"deleted": id})))
}

/* ───────── skills ───────── */
#[derive(Deserialize)]
struct SkillPatch { level: Option<i64>, years: Option<i64> }
async fn put_skill(State(st): State<AppState>, Path((id, sid)): Path<(String, i64)>, Json(b): Json<SkillPatch>) -> AppResult<Json<Value>> {
    let (c, mut u) = load(&st, &id).await?;
    check_skill(&c, sid)?;
    if let Some(l) = b.level { if !(0..=5).contains(&l) { return bad("level must be 0–5"); } }
    let now = now_ms();
    let diff = match b.level {
        Some(l) => { let d = engine::set_skill_level(&c, &mut u, now, sid, l); if let Some(y) = b.years { engine::set_skill(&mut u, sid, None, Some(y)); } d }
        None => { engine::set_skill(&mut u, sid, None, b.years); None }
    };
    persist(&st, &c, &u, diff).await
}
async fn delete_skill(State(st): State<AppState>, Path((id, sid)): Path<(String, i64)>) -> AppResult<Json<Value>> {
    let (c, mut u) = load(&st, &id).await?;
    let d = engine::remove_skill(&c, &mut u, now_ms(), sid);
    persist(&st, &c, &u, d).await
}
#[derive(Deserialize)]
struct NewSkill { name: String }
async fn create_custom_skill(State(st): State<AppState>, Json(b): Json<NewSkill>) -> AppResult<Json<Value>> {
    if b.name.trim().is_empty() { return bad("name is required"); }
    Ok(Json(serde_json::to_value(db::add_custom_skill(&st.db, &b.name).await?).unwrap()))
}

/* ───────── goal ───────── */
fn validate_targets(c: &Catalog, t: &BTreeMap<i64, i64>) -> AppResult<()> {
    if t.is_empty() { return bad("a goal needs at least one skill"); }
    for (&id, &l) in t { check_skill(c, id)?; if !(1..=5).contains(&l) { return bad("target levels must be 1–5"); } }
    Ok(())
}
async fn put_goal(State(st): State<AppState>, Path(id): Path<String>, Json(mut g): Json<GoalInput>) -> AppResult<Json<Value>> {
    let (c, mut u) = load(&st, &id).await?;
    validate_targets(&c, &g.targets)?;
    if g.title.trim().is_empty() { return bad("title is required"); }
    g.title = g.title.trim().chars().take(80).collect();
    if let Some(t) = g.template_id.as_deref() { if c.goal(t).is_none() { return bad("unknown template"); } }
    let themes = db::theme_names(&st.db).await?;
    if let Some(t) = &g.theme { if !themes.contains(t) { g.theme = None; } }
    engine::apply_goal(&c, &mut u, now_ms(), &g);
    persist(&st, &c, &u, None).await
}
#[derive(Deserialize)]
struct LevelBody { level: i64 }
async fn put_target(State(st): State<AppState>, Path((id, sid)): Path<(String, i64)>, Json(b): Json<LevelBody>) -> AppResult<Json<Value>> {
    let (c, mut u) = load(&st, &id).await?;
    need_goal(&u)?; check_skill(&c, sid)?;
    if !(1..=5).contains(&b.level) { return bad("level must be 1–5"); }
    let now = now_ms();
    let d = if u.goal.as_ref().unwrap().targets.contains_key(&sid) { engine::set_target(&c, &mut u, now, sid, b.level) } else { engine::add_target(&c, &mut u, now, sid, b.level) };
    persist(&st, &c, &u, d).await
}
async fn delete_target(State(st): State<AppState>, Path((id, sid)): Path<(String, i64)>) -> AppResult<Json<Value>> {
    let (c, mut u) = load(&st, &id).await?;
    if need_goal(&u)?.targets.len() < 2 { return bad("a goal needs at least one skill"); }
    let d = engine::remove_target(&c, &mut u, now_ms(), sid);
    persist(&st, &c, &u, d).await
}
#[derive(Deserialize)]
struct PaceBody { pace: i64 }
async fn put_pace(State(st): State<AppState>, Path(id): Path<String>, Json(b): Json<PaceBody>) -> AppResult<Json<Value>> {
    let (c, mut u) = load(&st, &id).await?;
    need_goal(&u)?;
    let d = engine::set_pace(&c, &mut u, now_ms(), b.pace);
    persist(&st, &c, &u, d).await
}
async fn reset_goal(State(st): State<AppState>, Path(id): Path<String>) -> AppResult<Json<Value>> {
    let (c, mut u) = load(&st, &id).await?;
    need_goal(&u)?;
    let d = engine::reset_targets(&c, &mut u, now_ms());
    persist(&st, &c, &u, d).await
}

#[derive(Deserialize)]
struct PreviewBody { targets: BTreeMap<i64, i64>, pace: Option<i64> }
/// Live estimate for the goal wizard (nothing is stored).
async fn preview_goal(State(st): State<AppState>, Path(id): Path<String>, Json(b): Json<PreviewBody>) -> AppResult<Json<Value>> {
    let (c, mut u) = load(&st, &id).await?;
    validate_targets(&c, &b.targets)?;
    let now = now_ms();
    let hours = engine::estimate_hours(&c, &u, &b.targets);
    let fit = engine::fit(&u, &b.targets);
    engine::apply_goal(&c, &mut u, now, &GoalInput { kind: None, template_id: None, title: "preview".into(), direction: None, track: None, targets: b.targets.clone(), pace: b.pace, capstone: None, theme: None, content: None });
    let plan = engine::plan(&c, &u, now);
    let gaps = engine::gaps(&c, &u);
    let phases: Vec<usize> = (1..=3).map(|n| plan.steps.iter().filter(|s| s.phase == n).count()).collect();
    Ok(Json(json!({
        "fit": fit, "hours": hours, "weeks": plan.weeks, "pace": plan.pace, "steps": plan.todo_count,
        "phases": phases,
        "gaps": {"total": gaps.len(), "met": gaps.iter().filter(|g| g.status == "met").count(), "toBuild": gaps.iter().filter(|g| g.delta > 0).count()},
    })))
}

#[derive(Deserialize)]
struct DirQuery { direction: String }
async fn goal_options(State(st): State<AppState>, Path(id): Path<String>, Query(q): Query<DirQuery>) -> AppResult<Json<Value>> {
    if !["vertical", "horizontal", "newstack", "project"].contains(&q.direction.as_str()) { return bad("direction must be vertical, horizontal, newstack or project"); }
    let (c, u) = load(&st, &id).await?;
    Ok(Json(json!(engine::goal_options(&c, &u, &q.direction))))
}

/* ───────── gap / plan / progress ───────── */
async fn get_gaps(State(st): State<AppState>, Path(id): Path<String>) -> AppResult<Json<Value>> {
    let (c, u) = load(&st, &id).await?;
    let g = need_goal(&u)?;
    let gaps = engine::gaps(&c, &u);
    Ok(Json(json!({
        "gaps": gaps, "fit": engine::fit(&u, &g.targets),
        "counts": {"total": gaps.len(), "met": gaps.iter().filter(|x| x.status == "met").count(), "upgrade": gaps.iter().filter(|x| x.status == "upgrade").count(), "missing": gaps.iter().filter(|x| x.status == "missing").count()},
    })))
}
async fn get_plan(State(st): State<AppState>, Path(id): Path<String>) -> AppResult<Json<Value>> {
    let (c, u) = load(&st, &id).await?;
    need_goal(&u)?;
    Ok(Json(json!(engine::plan(&c, &u, now_ms()))))
}
async fn toggle_step(State(st): State<AppState>, Path((id, step)): Path<(String, String)>) -> AppResult<Json<Value>> {
    let (c, mut u) = load(&st, &id).await?;
    need_goal(&u)?;
    let now = now_ms();
    let r = engine::toggle_step(&c, &mut u, now, &step, now).ok_or_else(|| AppError::NotFound(format!("step {step} is not in this path")))?;
    db::save_user(&st.db, &u, now).await?;
    Ok(Json(json!({"result": r, "user": user_view(&c, &u, now)})))
}
async fn weekly_hours(State(st): State<AppState>, Path(id): Path<String>) -> AppResult<Json<Value>> {
    let (_, u) = load(&st, &id).await?;
    Ok(Json(json!({"weeks": engine::weekly_hours(&u, now_ms(), 6)})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WhatIf { action: String, skill_id: Option<i64>, pace: Option<i64> }
async fn whatif_preview(State(st): State<AppState>, Path(id): Path<String>, Json(b): Json<WhatIf>) -> AppResult<Json<Value>> {
    let (c, u) = load(&st, &id).await?;
    let g = need_goal(&u)?;
    let now = now_ms();
    let d = match b.action.as_str() {
        "remove" => { let s = b.skill_id.ok_or_else(|| AppError::BadRequest("skillId required".into()))?; if !g.targets.contains_key(&s) { return bad("that skill is not in the goal"); }
            engine::preview(&c, &u, now, |x| engine::apply_remove(x, s)) }
        "add" => { let s = b.skill_id.ok_or_else(|| AppError::BadRequest("skillId required".into()))?; check_skill(&c, s)?;
            engine::preview(&c, &u, now, |x| engine::apply_add(x, s, 3)) }
        "pace" => { let p = b.pace.ok_or_else(|| AppError::BadRequest("pace required".into()))?.clamp(1, 40); engine::preview(&c, &u, now, |x| engine::apply_pace(x, p)) }
        _ => return bad("action must be remove, add or pace"),
    };
    Ok(Json(json!({"diff": d})))
}
async fn whatif_apply(State(st): State<AppState>, Path(id): Path<String>, Json(b): Json<WhatIf>) -> AppResult<Json<Value>> {
    let (c, mut u) = load(&st, &id).await?;
    need_goal(&u)?;
    let now = now_ms();
    let d = match b.action.as_str() {
        "remove" => engine::remove_target(&c, &mut u, now, b.skill_id.ok_or_else(|| AppError::BadRequest("skillId required".into()))?),
        "add" => { let s = b.skill_id.ok_or_else(|| AppError::BadRequest("skillId required".into()))?; check_skill(&c, s)?; engine::add_target(&c, &mut u, now, s, 3) }
        "pace" => engine::set_pace(&c, &mut u, now, b.pace.ok_or_else(|| AppError::BadRequest("pace required".into()))?),
        _ => return bad("action must be remove, add or pace"),
    };
    persist(&st, &c, &u, d).await
}

/* ───────── recommendations: movies, videos, articles, playlists ───────── */
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecQuery { skill_id: Option<i64> }

fn video_json(id: Option<&str>, title: &str, channel: &str, kind: &str, query: &str, matched: &[String], published: Option<&str>, ai: bool) -> Value {
    // unresolved videos link to YouTube search restricted to "uploaded this year", so even the fallback stays fresh
    let search = format!("https://www.youtube.com/results?search_query={}&sp=EgQIBRAB", crate::agent::urlencode(if query.is_empty() { title } else { query }));
    let year = published.and_then(|d| d.get(..4)).and_then(|y| y.parse::<i64>().ok());
    match id {
        Some(id) => json!({"youtubeId": id, "title": title, "channel": channel, "kind": kind, "matched": matched, "published": published, "year": year, "ai": ai,
            "watchUrl": format!("https://www.youtube.com/watch?v={id}"), "thumbnail": format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"),
            "embedUrl": format!("https://www.youtube-nocookie.com/embed/{id}"), "searchUrl": search}),
        None => json!({"youtubeId": null, "title": title, "channel": channel, "kind": kind, "matched": matched, "published": null, "year": null, "ai": ai,
            "watchUrl": null, "thumbnail": null, "embedUrl": null, "searchUrl": search}),
    }
}

const DAY_MS: i64 = 86_400_000;

fn brief_for(c: &Catalog, g: &Goal) -> Brief {
    let mut t: Vec<(i64, i64)> = g.targets.iter().map(|(&id, &l)| (id, l)).collect();
    t.sort_by(|a, b| b.1.cmp(&a.1));
    Brief { key: content::key_for_goal(g), title: g.title.clone(), kind: g.kind.clone(), track: g.track.as_ref().map(|t| c.track_label(t)),
        skills: t.iter().take(14).map(|(id, _)| c.name(*id)).collect(), custom: g.template_id.is_none() }
}

/// Starts a background refresh when AI is configured and the stored content is missing or older than the TTL.
async fn auto_refresh(st: &AppState, c: &Catalog, g: &Goal, now: i64) -> AppResult<Value> {
    let key = content::key_for_goal(g);
    let run = db::run_get(&st.db, &key).await?;
    let ttl = st.enricher.settings().ttl_days * DAY_MS;
    let due = match &run {
        None => true,
        Some(r) if r.status == "running" => false,
        Some(r) if r.status == "done" => now - r.finished_at.unwrap_or(0) > ttl,
        Some(r) => now - r.finished_at.unwrap_or(0) > 3_600_000, // failed: retry after an hour
    };
    let configured = st.agent.cfg.configured();
    if configured && st.enricher.settings().auto_enrich && due && !st.enricher.is_running(&key) {
        let themes = db::theme_names(&st.db).await?;
        st.enricher.start(st.db.clone(), st.agent.clone(), st.yt.clone(), brief_for(c, g), themes);
    }
    let run = db::run_get(&st.db, &key).await?;
    let running = st.enricher.is_running(&key);
    Ok(json!({
        "key": key, "aiConfigured": configured, "auto": st.enricher.settings().auto_enrich,
        "status": if running { "running" } else { run.as_ref().map_or(if configured { "pending" } else { "off" }, |r| r.status.as_str()) },
        "finishedAt": run.as_ref().and_then(|r| r.finished_at), "counts": run.as_ref().map(|r| r.counts.clone()), "error": run.as_ref().and_then(|r| r.error.clone()),
        "model": run.as_ref().and_then(|r| r.model.clone()),
    }))
}

async fn recommendations(State(st): State<AppState>, Path(id): Path<String>, Query(q): Query<RecQuery>) -> AppResult<Json<Value>> {
    let (c, mut u) = load(&st, &id).await?;
    let g = need_goal(&u)?.clone();
    let now = now_ms();
    let cutoff = db::cutoff_date(now, st.enricher.settings().max_age_years);
    let key = content::key_for_goal(&g);
    let enrichment = auto_refresh(&st, &c, &g, now).await?;
    let plan = engine::plan(&c, &u, now);
    let mut playlists = db::playlists_for_theme(&st.db, &g.theme).await?;
    // playlists the agent found for this role come first (validated against Spotify before they were stored)
    let mut ai_lists: Vec<db::PlaylistRow> = db::goal_content(&st.db, &key, "playlist").await?.into_iter().filter_map(|(d, _)| Some(db::PlaylistRow {
        id: d["id"].as_str()?.into(), name: d["name"].as_str().unwrap_or("Playlist").into(), blurb: d["blurb"].as_str().unwrap_or("").into(), mood: d["mood"].as_str().unwrap_or("learn").into() })).collect();
    playlists.retain(|p| !ai_lists.iter().any(|a| a.id == p.id));
    ai_lists.extend(playlists);
    // hide playlists Spotify reports as not found (checked via its public oEmbed endpoint, cached in the DB)
    let all_lists = ai_lists.clone();
    let playlists = tokio::time::timeout(Duration::from_secs(4), st.enricher.healthy_playlists(&st.db, ai_lists, |p| p.id.as_str())).await.unwrap_or(all_lists);
    let moods = db::config_value(&st.db, "moods").await?;
    let default_mood = match plan.next().map(|s| s.kind.as_str()) { Some("build") => "build", Some("review") => "review", _ => "learn" };
    let ai_videos = db::goal_content(&st.db, &key, "video").await?;
    let ai_articles = db::goal_content(&st.db, &key, "article").await?;
    let ai_movies = db::goal_content(&st.db, &key, "movie").await?;

    // publish dates for videos that don't have one yet (cached in the DB, never blocks long)
    async fn dated(st: &AppState, ids: Vec<String>) -> BTreeMap<String, String> {
        let r = tokio::time::timeout(Duration::from_secs(5), join_all(ids.into_iter().map(|i| { let st = st.clone(); async move { let d = st.yt.published(&st.db, &i).await; (i, d) } }))).await.unwrap_or_default();
        r.into_iter().filter_map(|(i, d)| d.map(|d| (i, d))).collect()
    }
    let ai_vid_cards = |seen: &mut Vec<String>| -> Vec<Value> {
        ai_videos.iter().filter_map(|(d, p)| {
            let yid = d["youtubeId"].as_str();
            if let Some(y) = yid { if seen.contains(&y.to_string()) { return None; } seen.push(y.to_string()); }
            Some(video_json(yid, d["title"].as_str().unwrap_or(""), d["channel"].as_str().unwrap_or(""), d["kind"].as_str().unwrap_or("Tutorial"), d["query"].as_str().unwrap_or(""), &[], p.as_deref(), true))
        }).take(5).collect()
    };

    let (movies, videos, articles);
    if let Some(content) = &g.content {
        // custom goal: curated or agent-supplied content; videos without an id are resolved to real, recent ones
        let mut content = content.clone();
        let vids: Vec<Value> = content["videos"].as_array().cloned().unwrap_or_default();
        let st2 = st.clone();
        let cutoff2 = cutoff.clone();
        let resolved: Vec<Value> = tokio::time::timeout(Duration::from_secs(8), join_all(vids.into_iter().map(|mut v| { let st = st2.clone(); let cutoff = cutoff2.clone(); async move {
            let blank_channel = v["channel"].as_str().unwrap_or("").is_empty();
            if v["youtubeId"].as_str().is_none() {
                let query = v["query"].as_str().map(String::from).unwrap_or_else(|| format!("{} {}", v["title"].as_str().unwrap_or(""), v["channel"].as_str().unwrap_or("")));
                if let Some(r) = st.yt.resolve(&st.db, &query, Some(&cutoff)).await { v["youtubeId"] = json!(r.id); v["title"] = json!(r.title); v["channel"] = json!(r.channel); v["published"] = json!(r.published); }
            } else {
                let yid = v["youtubeId"].as_str().unwrap().to_string();
                if blank_channel { if let Some((_, ch)) = st.yt.meta(&st.db, &yid).await { v["channel"] = json!(ch); } }
                if v["published"].is_null() { if let Some(d) = st.yt.published(&st.db, &yid).await { v["published"] = json!(d); } }
            }
            v
        }}))).await.unwrap_or_default();
        if !resolved.is_empty() && resolved != content["videos"].as_array().cloned().unwrap_or_default() {
            content["videos"] = json!(resolved);
            u.goal.as_mut().unwrap().content = Some(content.clone());
            db::save_user(&st.db, &u, now).await?;
        }
        let neutral: Vec<Value> = db::movies(&st.db).await?.into_iter().filter(|m| m.tags == ["all"]).map(|m| json!({"title": m.title, "year": m.year, "kind": m.kind, "why": m.why, "matched": []})).collect();
        let mut mv: Vec<Value> = ai_movies.iter().take(3).map(|(m, _)| { let mut m = m.clone(); m["matched"] = json!([]); m["ai"] = json!(true); m }).collect();
        mv.extend(content["movies"].as_array().cloned().unwrap_or_default().into_iter().map(|mut m| { m["matched"] = json!([]); m }));
        mv.extend(neutral);
        let mut seen_m: Vec<String> = vec![];
        mv.retain(|m| { let t = m["title"].as_str().unwrap_or("").to_lowercase(); if seen_m.contains(&t) { false } else { seen_m.push(t); true } });
        movies = mv.into_iter().take(7).collect::<Vec<_>>();

        let mut seen: Vec<String> = vec![];
        let mut vs = ai_vid_cards(&mut seen);
        let own: Vec<Value> = content["videos"].as_array().cloned().unwrap_or_default().iter().filter(|v| v["youtubeId"].as_str().map_or(true, |y| !seen.contains(&y.to_string())))
            .map(|v| (v, v["published"].as_str().map(String::from))).filter(|(v, p)| v["youtubeId"].is_null() || !content::is_stale(p.as_deref(), v["title"].as_str().unwrap_or(""), &cutoff))
            .map(|(v, p)| video_json(v["youtubeId"].as_str(), v["title"].as_str().unwrap_or(""), v["channel"].as_str().unwrap_or(""), v["kind"].as_str().unwrap_or("Tutorial"), v["query"].as_str().unwrap_or(""), &[], p.as_deref(), false)).collect();
        if own.is_empty() && vs.is_empty() {
            // everything is older than the window and nothing fresher is known yet: show it (with its year) rather than nothing
            vs = content["videos"].as_array().cloned().unwrap_or_default().iter().map(|v| video_json(v["youtubeId"].as_str(), v["title"].as_str().unwrap_or(""), v["channel"].as_str().unwrap_or(""), v["kind"].as_str().unwrap_or("Tutorial"), v["query"].as_str().unwrap_or(""), &[], v["published"].as_str(), false)).collect();
        } else { vs.extend(own); }
        videos = vs.into_iter().take(8).collect::<Vec<_>>();

        let mut arts: Vec<Value> = ai_articles.iter().take(4).map(|(a, _)| { let mut a = a.clone(); a["matched"] = json!([]); a["ai"] = json!(true); a }).collect();
        arts.extend(content["articles"].as_array().cloned().unwrap_or_default().into_iter().map(|mut a| { a["matched"] = json!([]); a }));
        articles = arts.into_iter().take(7).collect::<Vec<_>>();
    } else {
        let ctx = engine::rec_ctx(&c, &u);
        let filter = q.skill_id;
        fn rank<T: Clone>(items: Vec<T>, n: usize, f: impl Fn(&T) -> Option<(f64, Vec<String>)>) -> Vec<(T, Vec<String>)> {
            let mut v: Vec<(T, f64, Vec<String>)> = items.into_iter().filter_map(|i| f(&i).map(|(s, w)| (i, s, w))).collect();
            v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            v.into_iter().take(n).map(|(i, _, w)| (i, w)).collect()
        }
        let mut mv: Vec<Value> = if filter.is_some() { vec![] } else { ai_movies.iter().take(3).map(|(m, _)| { let mut m = m.clone(); m["matched"] = json!([]); m["ai"] = json!(true); m }).collect() };
        if filter.is_none() {
            let have: Vec<String> = mv.iter().filter_map(|m| m["title"].as_str().map(|t| t.to_lowercase())).collect();
            mv.extend(rank(db::movies(&st.db).await?, 6, |m| engine::rec_score(&ctx, &c, None, &[], &m.tags)).into_iter().filter(|(m, _)| !have.contains(&m.title.to_lowercase()))
                .map(|(m, w)| json!({"title": m.title, "year": m.year, "kind": m.kind, "why": m.why, "matched": w})));
        }
        movies = mv.into_iter().take(7).collect();

        // videos: fresh AI finds first, then the best-matching library videos whose publish date is inside the window
        let mut seen: Vec<String> = vec![];
        let mut vs = if filter.is_some() { vec![] } else { ai_vid_cards(&mut seen) };
        let pool = rank(db::videos(&st.db).await?, 12, |v| engine::rec_score(&ctx, &c, filter, &v.skills, &v.tags));
        let dates = dated(&st, pool.iter().map(|(v, _)| v.youtube_id.clone()).collect()).await;
        let mut stale: Vec<Value> = vec![];
        let mut chans: BTreeMap<String, String> = BTreeMap::new();
        for (v, _) in pool.iter().filter(|(v, _)| v.channel.is_empty()).take(4) { if let Some((_, ch)) = tokio::time::timeout(Duration::from_secs(2), st.yt.meta(&st.db, &v.youtube_id)).await.ok().flatten() { chans.insert(v.youtube_id.clone(), ch); } }
        for (v, w) in &pool {
            if seen.contains(&v.youtube_id) { continue; }
            let d = dates.get(&v.youtube_id).map(String::as_str);
            let channel = if v.channel.is_empty() { chans.get(&v.youtube_id).cloned().unwrap_or_default() } else { v.channel.clone() };
            let card = video_json(Some(&v.youtube_id), &v.title, &channel, &v.kind, "", w, d, false);
            if content::is_stale(d, &v.title, &cutoff) && !v.evergreen { stale.push(card); } else { vs.push(card); }
        }
        if vs.is_empty() { vs = stale; } // nothing fresh known (offline / no AI key): better old than empty — the card shows its year
        videos = vs.into_iter().take(8).collect();

        let mut arts: Vec<Value> = if filter.is_some() { vec![] } else { ai_articles.iter().take(4).map(|(a, _)| { let mut a = a.clone(); a["matched"] = json!([]); a["ai"] = json!(true); a }).collect() };
        let have: Vec<String> = arts.iter().filter_map(|a| a["url"].as_str().map(String::from)).collect();
        arts.extend(rank(db::articles(&st.db).await?, 6, |a| engine::rec_score(&ctx, &c, filter, &a.skills, &a.tags)).into_iter().filter(|(a, _)| !have.contains(&a.url))
            .map(|(a, w)| json!({"title": a.title, "source": a.source, "url": a.url, "why": a.why, "matched": w})));
        articles = arts.into_iter().take(7).collect();
    }
    // people to follow: AI-found (profile link checked) first, then the curated list for this track/theme, always 3–5
    let mut people: Vec<Value> = db::goal_content(&st.db, &key, "influencer").await?.into_iter().take(4).map(|(mut d, _)| { d["ai"] = json!(true); d }).collect();
    {
        let wanted = [g.track.clone().unwrap_or_default(), g.theme.clone(), format!("theme:{}", g.theme)];
        let mut pool: Vec<(f64, db::InfluencerRow)> = db::influencers(&st.db).await?.into_iter().filter_map(|i| {
            let sc = if i.tags.iter().any(|t| wanted.contains(t)) { 2.0 } else if g.content.is_none() && i.tags.iter().any(|t| t == "all") { 0.5 } else { 0.0 };
            (sc > 0.0).then_some((sc, i))
        }).collect();
        pool.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, i) in pool {
            if people.len() >= 5 { break; }
            if people.iter().any(|p| p["url"] == i.url || p["name"].as_str().map_or(false, |n| n.eq_ignore_ascii_case(&i.name))) { continue; }
            people.push(json!({"name": i.name, "platform": i.platform, "url": i.url, "why": i.why, "verified": true, "ai": false}));
        }
        // nothing curated for this profession (and no AI key): honest search cards instead of unrelated tech creators
        let enc = |q: String| crate::agent::urlencode(&q);
        let fallbacks = [
            ("YouTube", format!("Top {} channels on YouTube", g.title), "Search results restricted to channels.", format!("https://www.youtube.com/results?search_query={}&sp=EgIQAg%253D%253D", enc(format!("{} how to", g.title)))),
            ("Instagram", format!("{} creators on Instagram", g.title), "Find working practitioners who share their craft.", crate::content::google_search(&format!("best {} creators to follow instagram", g.title))),
            ("Podcast", format!("{} podcasts", g.title), "Interviews with people doing the job.", crate::content::google_search(&format!("best {} podcasts", g.title))),
        ];
        for (plat, name, why, url) in fallbacks {
            if people.len() >= 3 { break; }
            people.push(json!({"name": name, "platform": plat, "url": url, "why": why, "verified": false, "ai": false, "search": true}));
        }
    }
    Ok(Json(json!({
        "theme": g.theme, "custom": g.content.is_some(), "movies": movies, "videos": videos, "articles": articles, "influencers": people,
        "music": {"theme": g.theme, "defaultMood": default_mood, "moods": moods, "playlists": playlists,
            "searchUrl": format!("https://open.spotify.com/search/{}", crate::agent::urlencode(&format!("{} playlist", g.title)))},
        "enrichment": enrichment, "freshness": {"cutoff": cutoff, "maxAgeYears": st.enricher.settings().max_age_years},
    })))
}

/* ───────── fresh content (AI-curated, verified, stored in the DB) ───────── */
async fn content_status(State(st): State<AppState>) -> AppResult<Json<Value>> {
    let cat = db::load_catalog(&st.db).await?;
    let runs = db::runs(&st.db).await?;
    let running: Vec<&str> = runs.iter().filter(|r| st.enricher.is_running(&r.goal_key)).map(|r| r.goal_key.as_str()).collect();
    Ok(Json(json!({
        "aiConfigured": st.agent.cfg.configured(), "model": st.agent.cfg.model, "settings": {"autoEnrich": st.enricher.settings().auto_enrich, "maxAgeYears": st.enricher.settings().max_age_years, "ttlDays": st.enricher.settings().ttl_days},
        "totals": db::content_totals(&st.db).await?, "goalCount": cat.goals.len(), "refreshed": runs.iter().filter(|r| r.status == "done").count(), "running": running.len(), "runs": runs,
    })))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct EnrichBody { user_id: Option<String>, goal_key: Option<String>, all: bool }

async fn content_enrich(State(st): State<AppState>, Json(b): Json<EnrichBody>) -> AppResult<Json<Value>> {
    if !st.agent.cfg.configured() { return bad("AI is not configured — set AI_API_KEY in .env to fetch fresh content"); }
    let c = db::load_catalog(&st.db).await?;
    let mut briefs: Vec<Brief> = vec![];
    if let Some(uid) = &b.user_id {
        let u = db::load_user(&st.db, uid).await?.ok_or_else(|| AppError::NotFound(format!("user {uid} not found")))?;
        briefs.push(brief_for(&c, need_goal(&u)?));
    }
    if let Some(k) = &b.goal_key {
        let t = c.goal(k).ok_or_else(|| AppError::BadRequest("unknown goal key (custom goals are refreshed with userId)".into()))?;
        briefs.push(Brief { key: t.id.clone(), title: t.title.clone(), kind: t.kind.clone(), track: t.track.as_ref().map(|x| c.track_label(x)), custom: false,
            skills: { let mut v: Vec<_> = t.skills.iter().collect(); v.sort_by(|a, b| b.1.cmp(a.1)); v.iter().take(14).map(|(id, _)| c.name(**id)).collect() } });
    }
    if b.all {
        for t in &c.goals {
            briefs.push(Brief { key: t.id.clone(), title: t.title.clone(), kind: t.kind.clone(), track: t.track.as_ref().map(|x| c.track_label(x)), custom: false,
                skills: { let mut v: Vec<_> = t.skills.iter().collect(); v.sort_by(|a, b| b.1.cmp(a.1)); v.iter().take(14).map(|(id, _)| c.name(**id)).collect() } });
        }
        for uid in db::list_user_ids(&st.db).await? {
            if let Some(g) = db::load_user(&st.db, &uid).await?.and_then(|u| u.goal) { if g.template_id.is_none() { briefs.push(brief_for(&c, &g)); } }
        }
    }
    if briefs.is_empty() { return bad("pass userId, goalKey or all=true"); }
    let themes = db::theme_names(&st.db).await?;
    let (mut started, mut busy) = (vec![], vec![]);
    let mut seen = std::collections::HashSet::new();
    for br in briefs {
        if !seen.insert(br.key.clone()) { continue; }
        let key = br.key.clone();
        if st.enricher.start(st.db.clone(), st.agent.clone(), st.yt.clone(), br, themes.clone()) { started.push(key); } else { busy.push(key); }
    }
    Ok(Json(json!({"started": started, "alreadyRunning": busy})))
}

/* ───────── team ───────── */
async fn team_matrix(State(st): State<AppState>) -> AppResult<Json<Value>> {
    let cat = db::load_catalog(&st.db).await?;
    let mut users = vec![];
    for id in db::list_user_ids(&st.db).await? { if let Some(u) = db::load_user(&st.db, &id).await? { users.push(u); } }
    let mut counts: BTreeMap<i64, usize> = BTreeMap::new();
    for u in &users {
        let mut ids: Vec<i64> = u.skills.keys().copied().collect();
        if let Some(g) = &u.goal { ids.extend(g.targets.keys().copied()); }
        ids.sort(); ids.dedup();
        for id in ids { *counts.entry(id).or_default() += 1; }
    }
    let mut cols: Vec<(i64, usize)> = counts.into_iter().collect();
    cols.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| cat.name(a.0).cmp(&cat.name(b.0))));
    cols.truncate(14);
    Ok(Json(json!({
        "skills": cols.iter().map(|(id, _)| json!({"id": id, "name": cat.name(*id)})).collect::<Vec<_>>(),
        "rows": users.iter().map(|u| json!({
            "userId": u.id, "name": u.name,
            "levels": cols.iter().map(|(id, _)| (id.to_string(), engine::level(u, *id))).collect::<BTreeMap<_, _>>(),
            "targets": cols.iter().filter_map(|(id, _)| u.goal.as_ref().and_then(|g| g.targets.get(id)).map(|t| (id.to_string(), *t))).collect::<BTreeMap<_, _>>(),
        })).collect::<Vec<_>>(),
    })))
}

/* ───────── agent ───────── */
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgentBody { user_id: String, text: Option<String>, skill_id: Option<i64>, simulate_outage: Option<bool> }

async fn agent_ctx(st: &AppState, user_id: &str) -> AppResult<(Catalog, User, Vec<db::Career>, Vec<String>)> {
    let (c, u) = load(st, user_id).await?;
    Ok((c, u, db::careers(&st.db).await?, db::theme_names(&st.db).await?))
}
fn text_of(b: &AgentBody) -> AppResult<String> {
    let t = b.text.clone().unwrap_or_default();
    let t = t.trim();
    if t.is_empty() { return bad("text is required"); }
    Ok(t.chars().take(600).collect())
}
async fn agent_interpret(State(st): State<AppState>, Json(b): Json<AgentBody>) -> AppResult<Json<Value>> {
    let text = text_of(&b)?;
    let (cat, user, careers, themes) = agent_ctx(&st, &b.user_id).await?;
    let ctx = Ctx { cat: &cat, user: &user, careers: &careers, themes: &themes, now: now_ms() };
    Ok(Json(json!(st.agent.interpret_goal(&ctx, &text, b.simulate_outage.unwrap_or(false)).await)))
}
async fn agent_explain(State(st): State<AppState>, Json(b): Json<AgentBody>) -> AppResult<Json<Value>> {
    let sid = b.skill_id.ok_or_else(|| AppError::BadRequest("skillId is required".into()))?;
    let (cat, user, careers, themes) = agent_ctx(&st, &b.user_id).await?;
    need_goal(&user)?; check_skill(&cat, sid)?;
    let ctx = Ctx { cat: &cat, user: &user, careers: &careers, themes: &themes, now: now_ms() };
    Ok(Json(json!(st.agent.explain_skill(&ctx, sid, b.simulate_outage.unwrap_or(false)).await)))
}
async fn agent_chat(State(st): State<AppState>, Json(b): Json<AgentBody>) -> AppResult<Json<Value>> {
    let text = text_of(&b)?;
    let (cat, user, careers, themes) = agent_ctx(&st, &b.user_id).await?;
    let ctx = Ctx { cat: &cat, user: &user, careers: &careers, themes: &themes, now: now_ms() };
    Ok(Json(json!(st.agent.chat(&ctx, &text, b.simulate_outage.unwrap_or(false)).await)))
}

async fn admin_reset(State(st): State<AppState>) -> AppResult<Json<Value>> {
    db::reset_demo(&st.db).await?;
    Ok(Json(json!({"ok": true})))
}
