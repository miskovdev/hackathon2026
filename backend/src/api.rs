use crate::agent::Agent;
use crate::config::Settings;
use crate::domain::*;
use crate::graph::{self, status_from_str, status_str, SkillGraph};
use crate::store::Store;
use axum::extract::{Path as UrlPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use std::sync::Arc;
use tower_http::services::{ServeDir, ServeFile};

pub struct App {
    pub store: Arc<Store>,
    pub graph: SkillGraph,
    pub agent: Arc<Agent>,
    pub settings: Settings,
}

pub type Shared = Arc<App>;

pub fn router(app: App) -> Router {
    let shared: Shared = Arc::new(app);
    let api = Router::new()
        .route("/api/health", get(health))
        .route("/api/skills", get(list_skills))
        .route("/api/roles", get(list_roles))
        .route("/api/users", get(list_users).post(create_user))
        .route("/api/users/{id}", get(get_user))
        .route("/api/users/{id}/skills", put(put_skill))
        .route("/api/users/{id}/skills/{skill_id}", delete(delete_skill))
        .route("/api/users/{id}/goal", put(put_goal))
        .route("/api/users/{id}/extras", post(add_extra))
        .route("/api/users/{id}/extras/{skill_id}", delete(remove_extra))
        .route("/api/users/{id}/gap", post(gap_analysis))
        .route("/api/users/{id}/path", post(path))
        .route(
            "/api/users/{id}/steps/{step_id}/complete",
            post(complete_step),
        )
        .route("/api/agent/explain", post(explain))
        .route("/api/agent/goal", post(match_goal));

    // The Rust binary serves the built UI, so one port is the whole service.
    let ui_root = shared.settings.get_with("UI_DIST", "../frontend/dist");
    let ui = ServeDir::new(&ui_root).fallback(ServeFile::new(format!("{ui_root}/index.html")));
    api.with_state(shared).fallback_service(ui)
}

/// Domain errors carry their own status; the JSON shape is fixed for the frontend.
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
}

impl From<DomainError> for ApiError {
    fn from(e: DomainError) -> Self {
        let code = match &e {
            DomainError::UserNotFound(_) => "user_not_found",
            DomainError::RoleNotFound(_) => "role_not_found",
            DomainError::StepNotFound(_) => "step_not_found",
            DomainError::SkillNotFound(_) => "skill_not_found",
            DomainError::LevelOutOfRange(_) => "level_out_of_range",
            DomainError::EmptyGoal => "empty_goal",
            DomainError::Storage(_) => "storage",
        };
        ApiError {
            status: StatusCode::from_u16(e.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            code,
            message: e.to_string(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = serde_json::json!({ "error": { "code": self.code, "message": self.message } });
        (self.status, axum::Json(body)).into_response()
    }
}

type ApiResult<T> = Result<T, ApiError>;

#[derive(Deserialize)]
struct NewUser {
    name: String,
    goal: Goal,
}

#[derive(Deserialize)]
struct SkillInput {
    skill_id: SkillId,
    level: u8,
    #[serde(default)]
    years_experience: f64,
}

#[derive(Deserialize)]
struct GoalInput {
    kind: GoalKind,
    label: String,
    #[serde(default)]
    free_text: String,
}

#[derive(Deserialize)]
struct ExtraInput {
    skill_id: SkillId,
    level: u8,
}

#[derive(Deserialize)]
struct ExplainInput {
    user_id: UserId,
    skill_id: SkillId,
}

#[derive(Deserialize)]
struct GoalMatchInput {
    text: String,
}

async fn health(State(app): State<Shared>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "llm_enabled": app.settings.llm_enabled(),
        "llm_model": app.agent.model(),
        "llm_config_from": app.settings.source("LLM_BASE_URL"),
        "ui_dist": app.settings.get_with("UI_DIST", "../frontend/dist"),
    }))
}

async fn list_skills(State(app): State<Shared>) -> Json<Vec<Skill>> {
    Json(app.graph.all().cloned().collect())
}

async fn list_roles(State(app): State<Shared>) -> ApiResult<Json<Vec<Role>>> {
    Ok(Json(app.store.roles().await?))
}

async fn create_user(
    State(app): State<Shared>,
    Json(input): Json<NewUser>,
) -> ApiResult<(StatusCode, Json<UserProfile>)> {
    if input.goal.label.trim().is_empty() {
        return Err(DomainError::EmptyGoal.into());
    }
    let id = app
        .store
        .create_user(
            &input.name,
            kind_str(input.goal.kind),
            &input.goal.label,
            &input.goal.free_text,
        )
        .await?;
    materialize(&app, id).await?;
    Ok((StatusCode::CREATED, Json(profile(&app, id).await?)))
}

async fn list_users(State(app): State<Shared>) -> ApiResult<Json<Vec<UserProfile>>> {
    let users = app.store.users().await?;
    let mut out = Vec::new();
    for (id, _) in users {
        out.push(profile(&app, id).await?);
    }
    Ok(Json(out))
}

async fn get_user(
    State(app): State<Shared>,
    UrlPath(id): UrlPath<UserId>,
) -> ApiResult<Json<UserProfile>> {
    if !app.store.user_exists(id).await? {
        return Err(DomainError::UserNotFound(id).into());
    }
    Ok(Json(profile(&app, id).await?))
}

async fn put_skill(
    State(app): State<Shared>,
    UrlPath(id): UrlPath<UserId>,
    Json(input): Json<SkillInput>,
) -> ApiResult<Json<UserProfile>> {
    if input.level < MIN_LEVEL || input.level > MAX_LEVEL {
        return Err(DomainError::LevelOutOfRange(input.level).into());
    }
    if !app.graph.has(input.skill_id) {
        return Err(DomainError::SkillNotFound(input.skill_id).into());
    }
    app.store
        .set_user_skill(id, input.skill_id, input.level, input.years_experience)
        .await?;
    Ok(Json(profile(&app, id).await?))
}

async fn delete_skill(
    State(app): State<Shared>,
    UrlPath((id, skill_id)): UrlPath<(UserId, SkillId)>,
) -> ApiResult<Json<UserProfile>> {
    app.store.remove_user_skill(id, skill_id).await?;
    Ok(Json(profile(&app, id).await?))
}

async fn put_goal(
    State(app): State<Shared>,
    UrlPath(id): UrlPath<UserId>,
    Json(input): Json<GoalInput>,
) -> ApiResult<Json<UserProfile>> {
    if input.label.trim().is_empty() {
        return Err(DomainError::EmptyGoal.into());
    }
    app.store
        .set_goal(id, kind_str(input.kind), &input.label, &input.free_text)
        .await?;
    app.store.clear_goal_skills(id).await?;
    materialize(&app, id).await?;
    Ok(Json(profile(&app, id).await?))
}

async fn add_extra(
    State(app): State<Shared>,
    UrlPath(id): UrlPath<UserId>,
    Json(input): Json<ExtraInput>,
) -> ApiResult<Json<UserProfile>> {
    if input.level < MIN_LEVEL || input.level > MAX_LEVEL {
        return Err(DomainError::LevelOutOfRange(input.level).into());
    }
    if app.graph.get(input.skill_id).is_none() {
        return Err(DomainError::SkillNotFound(input.skill_id).into());
    }
    app.store
        .add_goal_skill(id, input.skill_id, input.level, "extra")
        .await?;
    Ok(Json(profile(&app, id).await?))
}

async fn remove_extra(
    State(app): State<Shared>,
    UrlPath((id, skill_id)): UrlPath<(UserId, SkillId)>,
) -> ApiResult<Json<UserProfile>> {
    app.store.remove_goal_skill(id, skill_id).await?;
    Ok(Json(profile(&app, id).await?))
}

async fn gap_analysis(
    State(app): State<Shared>,
    UrlPath(id): UrlPath<UserId>,
) -> ApiResult<Json<GapReport>> {
    let goal = app.store.goal_of(id).await?;
    let goal_skills = app.store.goal_skills(id).await?;
    let reqs = graph::requirements(&app.graph, &goal_skills, &goal.1)?;
    let levels = app.store.levels(id).await?;
    Ok(Json(graph::gap(&app.graph, &reqs, &levels, &goal.1)))
}

async fn path(
    State(app): State<Shared>,
    UrlPath(id): UrlPath<UserId>,
) -> ApiResult<Json<PathResponse>> {
    if !app.store.user_exists(id).await? {
        return Err(DomainError::UserNotFound(id).into());
    }
    let previous_id = app.store.latest_path_id(id).await?;
    let previous = match previous_id {
        Some(path_id) => stored_steps(&app, path_id).await?,
        None => Vec::new(),
    };
    let goal = app.store.goal_of(id).await?;
    let (path_id, steps) = recompute(&app, id).await?;
    Ok(Json(PathResponse {
        path: PathHeader {
            id: path_id,
            user_id: id,
            goal_snapshot: goal.1,
        },
        changes: graph::diff(&previous, &steps),
        steps,
    }))
}

async fn complete_step(
    State(app): State<Shared>,
    UrlPath((id, step_id)): UrlPath<(UserId, StepId)>,
) -> ApiResult<Json<ProgressReport>> {
    if !app.store.user_exists(id).await? {
        return Err(DomainError::UserNotFound(id).into());
    }
    let previous_id = app.store.latest_path_id(id).await?;
    let previous = match previous_id {
        Some(path_id) => stored_steps(&app, path_id).await?,
        None => Vec::new(),
    };
    let Some((skill_id, target)) = app.store.step_target(id, step_id).await? else {
        return Err(DomainError::StepNotFound(step_id).into());
    };

    // Finishing a step raises the skill to the level the path asked for.
    let years = app
        .store
        .user_skills(id)
        .await?
        .into_iter()
        .find(|(s, _, _, _)| *s == skill_id)
        .map(|(_, _, _, y)| y)
        .unwrap_or(0.0);
    app.store
        .set_user_skill(id, skill_id, target, years + 0.5)
        .await?;

    let (path_id, steps) = recompute(&app, id).await?;
    Ok(Json(ProgressReport {
        path_id,
        completed_step_id: step_id,
        changes: graph::diff(&previous, &steps),
        steps,
    }))
}

async fn explain(
    State(app): State<Shared>,
    Json(input): Json<ExplainInput>,
) -> ApiResult<Json<ExplainPayload>> {
    if !app.graph.has(input.skill_id) {
        return Err(DomainError::SkillNotFound(input.skill_id).into());
    }
    let goal = app.store.goal_of(input.user_id).await?;
    let levels = app.store.levels(input.user_id).await?;
    let current = levels.get(&input.skill_id).copied().unwrap_or(0);
    let target = app
        .store
        .goal_skills(input.user_id)
        .await?
        .into_iter()
        .find(|(id, _)| *id == input.skill_id)
        .map(|(_, level)| level)
        .unwrap_or(MIN_LEVEL);
    Ok(Json(
        app.agent
            .explain(&app.graph, input.skill_id, &goal.1, current, target)
            .await,
    ))
}

async fn match_goal(
    State(app): State<Shared>,
    Json(input): Json<GoalMatchInput>,
) -> ApiResult<Json<GoalMatchPayload>> {
    Ok(Json(app.agent.match_goal(&app.graph, &input.text).await))
}

/// A goal becomes rows in `goal_skills`: role presets, or the token match for a
/// free-text project/stack goal. The LLM adds the label; the data stays graph-based.
async fn materialize(app: &Shared, user: UserId) -> Result<(), ApiError> {
    let (kind, label, free_text) = app.store.goal_of(user).await?;
    if kind == "role" {
        let pairs = app.store.role_skill_pairs(&label).await?;
        if pairs.is_empty() {
            // A label that is not a preset, e.g. a user-typed role: match it to skills.
            let matched = app.agent.match_goal(&app.graph, &label).await;
            if matched.skills.is_empty() {
                return Err(DomainError::RoleNotFound(label.clone()).into());
            }
            for m in &matched.skills {
                app.store
                    .add_goal_skill(
                        user,
                        m.skill_id,
                        level_from_confidence(m.confidence),
                        "goal",
                    )
                    .await?;
            }
        }
        for (skill, level) in pairs {
            app.store.add_goal_skill(user, skill, level, "role").await?;
        }
    } else {
        let text = if free_text.is_empty() {
            &label
        } else {
            &free_text
        };
        let matched = app.agent.match_goal(&app.graph, text).await;
        if matched.skills.is_empty() {
            return Err(DomainError::EmptyGoal.into());
        }
        for m in &matched.skills {
            app.store
                .add_goal_skill(
                    user,
                    m.skill_id,
                    level_from_confidence(m.confidence),
                    "goal",
                )
                .await?;
        }
    }
    Ok(())
}

fn level_from_confidence(confidence: f64) -> u8 {
    ((confidence * 4.0).round() as u8).clamp(MIN_LEVEL, MAX_LEVEL)
}

async fn recompute(app: &Shared, user: UserId) -> Result<(i64, Vec<PathStep>), ApiError> {
    let goal = app.store.goal_of(user).await?;
    let goal_skills = app.store.goal_skills(user).await?;
    let reqs = graph::requirements(&app.graph, &goal_skills, &goal.1)?;
    let levels = app.store.levels(user).await?;
    let planned = graph::build_path(&app.graph, &reqs, &levels);
    let rows: Vec<(usize, SkillId, u8, &str, &str, String)> = planned
        .iter()
        .map(|s| {
            (
                s.position,
                s.skill_id,
                s.target_level,
                status_str(s.status),
                s.reason.as_str(),
                serde_json::to_string(&s.blocked_by).unwrap_or_else(|_| "[]".to_string()),
            )
        })
        .collect();
    let path_id = app.store.save_path(user, &goal.1, &rows).await?;
    let steps = stored_steps(app, path_id).await?;
    Ok((path_id, steps))
}

async fn stored_steps(app: &Shared, path_id: i64) -> Result<Vec<PathStep>, ApiError> {
    let rows = app.store.path_steps(path_id).await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, position, skill_id, target, status, reason, blocked_by)| PathStep {
                id,
                position,
                skill_id,
                name: app.graph.name(skill_id),
                target_level: target,
                status: status_from_str(&status),
                blocked_by: serde_json::from_str(&blocked_by).unwrap_or_default(),
                reason,
            },
        )
        .collect())
}

async fn profile(app: &Shared, user: UserId) -> Result<UserProfile, ApiError> {
    let (kind, label, free_text) = app.store.goal_of(user).await?;
    let skills = app
        .store
        .user_skills(user)
        .await?
        .into_iter()
        .map(|(skill_id, name, level, years_experience)| UserSkill {
            skill_id,
            name,
            level,
            years_experience,
        })
        .collect();
    Ok(UserProfile {
        id: user,
        name: app
            .store
            .users()
            .await?
            .into_iter()
            .find(|(id, _)| *id == user)
            .map(|(_, name)| name)
            .unwrap_or_default(),
        goal: Goal {
            kind: goal_kind(&kind),
            label,
            free_text,
        },
        skills,
    })
}

fn kind_str(kind: GoalKind) -> &'static str {
    match kind {
        GoalKind::Role => "role",
        GoalKind::Project => "project",
        GoalKind::Stack => "stack",
    }
}

fn goal_kind(kind: &str) -> GoalKind {
    match kind {
        "project" => GoalKind::Project,
        "stack" => GoalKind::Stack,
        _ => GoalKind::Role,
    }
}
