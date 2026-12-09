//! Domain types shared by the engine, the database layer and the API.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Skill {
    pub id: i64,
    pub name: String,
    pub parent_id: Option<i64>,
    pub custom: bool,
}

fn null_as_zero<'de, D: serde::Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    Ok(Option::<i64>::deserialize(d)?.unwrap_or(0))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalTpl {
    pub id: String,
    pub kind: String, // role | stack | project
    pub title: String,
    pub track: Option<String>,
    #[serde(default, deserialize_with = "null_as_zero")]
    pub rank: i64,
    pub ladder: Option<String>,
    pub blurb: String,
    pub capstone: String,
    pub theme: String,
    pub keywords: Vec<String>,
    pub skills: BTreeMap<i64, i64>,
}

#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub skills: BTreeMap<i64, Skill>,
    pub goals: Vec<GoalTpl>,
    pub tracks: HashMap<String, String>, // track id -> label
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserSkill {
    pub level: i64,
    pub years: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub kind: String,
    pub template_id: Option<String>,
    pub title: String,
    pub direction: String,
    pub track: Option<String>,
    pub from_role: Option<String>,
    pub targets: BTreeMap<i64, i64>,
    pub baseline: BTreeMap<i64, i64>,
    pub pace: i64,
    pub created_at: i64,
    pub capstone: Option<String>,
    pub theme: String,
    pub content: Option<Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Done {
    pub at: i64,
    pub hours: i64,
    pub label: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Change {
    pub at: i64,
    pub label: String,
    pub summary: String,
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct User {
    pub id: String,
    pub name: String,
    pub role_id: Option<String>,
    pub years: i64,
    pub skills: BTreeMap<i64, UserSkill>,
    pub goal: Option<Goal>,
    pub done: BTreeMap<String, Done>,
    pub changes: Vec<Change>,
}

/// Input for creating/replacing a user's goal.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalInput {
    pub kind: Option<String>,
    pub template_id: Option<String>,
    pub title: String,
    pub direction: Option<String>,
    pub track: Option<String>,
    pub targets: BTreeMap<i64, i64>,
    pub pace: Option<i64>,
    pub capstone: Option<String>,
    pub theme: Option<String>,
    pub content: Option<Value>,
}
