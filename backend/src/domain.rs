use serde::{Deserialize, Serialize};
use thiserror::Error;

pub type SkillId = i64;
pub type StepId = i64;
pub type UserId = i64;
pub type RoleId = i64;

pub const MIN_LEVEL: u8 = 1;
pub const MAX_LEVEL: u8 = 5;

/// A node of the skill graph. `parent_id` is the only edge the challenge gives us.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    pub id: SkillId,
    pub name: String,
    pub parent_id: Option<SkillId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalKind {
    Role,
    Project,
    Stack,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goal {
    pub kind: GoalKind,
    pub label: String,
    #[serde(default)]
    pub free_text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserSkill {
    pub skill_id: SkillId,
    pub name: String,
    pub level: u8,
    pub years_experience: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserProfile {
    pub id: UserId,
    pub name: String,
    pub goal: Goal,
    pub skills: Vec<UserSkill>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Role {
    pub id: RoleId,
    pub name: String,
    pub description: String,
    pub required_skills: Vec<RoleSkill>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoleSkill {
    pub skill_id: SkillId,
    pub name: String,
    pub required_level: u8,
}

/// One skill the goal demands, and how it got there.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Requirement {
    pub skill_id: SkillId,
    pub name: String,
    pub required_level: u8,
    pub reason: String,
    pub prerequisite_of: Option<SkillId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GapItem {
    pub skill_id: SkillId,
    pub name: String,
    pub required_level: u8,
    pub current_level: u8,
    pub reason: String,
    /// The skill that pulled this one in as a prerequisite, if it did.
    pub prerequisite_of: Option<SkillId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GapReport {
    pub goal: String,
    pub missing: Vec<GapItem>,
    pub insufficient: Vec<GapItem>,
    pub covered: Vec<GapItem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    Active,
    Done,
    Blocked,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PathStep {
    pub id: StepId,
    pub position: usize,
    pub skill_id: SkillId,
    pub name: String,
    pub target_level: u8,
    pub status: StepStatus,
    /// Skill ids that must be learned before this step can start.
    pub blocked_by: Vec<SkillId>,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PathHeader {
    pub id: i64,
    pub user_id: UserId,
    pub goal_snapshot: String,
}

/// What a recomputation did to the path. Shown in the UI as the progress check.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PathChanges {
    pub newly_active: Vec<SkillId>,
    pub newly_blocked: Vec<SkillId>,
    pub added_steps: Vec<SkillId>,
    pub removed_steps: Vec<SkillId>,
    pub invalidated_steps: Vec<SkillId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProgressReport {
    pub path_id: i64,
    pub completed_step_id: StepId,
    pub changes: PathChanges,
    pub steps: Vec<PathStep>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PathResponse {
    pub path: PathHeader,
    /// What the recomputation did, relative to the path the user had before.
    pub changes: PathChanges,
    pub steps: Vec<PathStep>,
}

/// The agent layer. `source` is how the answer was produced, `degraded` is the
/// signal the UI shows when the model call did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Llm,
    Fallback,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Resource {
    pub title: String,
    pub kind: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExplainPayload {
    pub skill_id: SkillId,
    pub source: Source,
    pub degraded: bool,
    pub summary: String,
    pub focus: Vec<String>,
    pub resources: Vec<Resource>,
    pub exercise: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GoalMatch {
    pub skill_id: SkillId,
    pub name: String,
    pub confidence: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GoalMatchPayload {
    pub source: Source,
    pub degraded: bool,
    pub label: String,
    pub skills: Vec<GoalMatch>,
    pub note: String,
}

#[derive(Error, Debug)]
pub enum DomainError {
    #[error("user {0} not found")]
    UserNotFound(UserId),
    #[error("skill {0} is not in the skill graph")]
    SkillNotFound(SkillId),
    #[error("role {0} not found")]
    RoleNotFound(String),
    #[error("step {0} is not in the current path")]
    StepNotFound(StepId),
    #[error("level must be between {MIN_LEVEL} and {MAX_LEVEL}, got {0}")]
    LevelOutOfRange(u8),
    #[error("goal label must not be empty")]
    EmptyGoal,
    #[error("storage: {0}")]
    Storage(String),
}

impl DomainError {
    pub fn status(&self) -> u16 {
        use DomainError::*;
        match self {
            UserNotFound(_) | RoleNotFound(_) | StepNotFound(_) => 404,
            SkillNotFound(_) | LevelOutOfRange(_) | EmptyGoal => 400,
            Storage(_) => 500,
        }
    }
}
