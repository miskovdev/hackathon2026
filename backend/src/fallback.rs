use crate::domain::{ExplainPayload, GoalMatch, GoalMatchPayload, Resource, SkillId, Source};
use crate::graph::SkillGraph;
use std::collections::HashMap;

/// Deterministic answers for the agent feature. The LLM is the upgrade; this is the
/// floor the service stands on when the model call fails, so a demo never dead-ends.
pub fn explain(
    graph: &SkillGraph,
    skill_id: SkillId,
    goal_label: &str,
    current_level: u8,
    target_level: u8,
    note: &str,
) -> ExplainPayload {
    let name = graph.name(skill_id);
    let parents = graph.parent_chain(skill_id);
    let mut focus: Vec<String> = parents
        .iter()
        .map(|p| format!("build {} first", graph.name(*p)))
        .collect();
    for child in graph.children(skill_id) {
        focus.push(format!("{} unlocks {}", name, graph.name(child)));
    }
    let resources = resources_for(graph, skill_id, &parents);
    ExplainPayload {
        skill_id,
        source: Source::Fallback,
        degraded: true,
        summary: format!(
            "{name} is required by {goal_label} at level {target_level}; you are at level {current_level}."
        ),
        focus,
        resources,
        exercise: format!(
            "Ship a small project that uses {name} at level {target_level}, then check it against {goal_label}."
        ),
        note: note.to_string(),
    }
}

pub fn resources_for(graph: &SkillGraph, skill_id: SkillId, parents: &[SkillId]) -> Vec<Resource> {
    let name = graph.name(skill_id);
    let mut out = vec![Resource {
        title: format!("{name} official documentation"),
        kind: "docs".to_string(),
        url: format!("https://www.google.com/search?q={name}+documentation"),
    }];
    if let Some(parent) = parents.first() {
        out.push(Resource {
            title: format!("{} exercises before {}", graph.name(*parent), name),
            kind: "practice".to_string(),
            url: format!("https://www.google.com/search?q={name}+exercises"),
        });
    }
    out.push(Resource {
        title: format!("{name} in a real project"),
        kind: "project".to_string(),
        url: format!("https://www.google.com/search?q={name}+project+tutorial"),
    });
    let _ = graph;
    out
}

/// Free-text goal → skill ids, by token match against the graph. Deterministic, no model.
pub fn goal_match(graph: &SkillGraph, text: &str) -> GoalMatchPayload {
    let tokens: Vec<String> = normalize(text);
    let mut scored: Vec<GoalMatch> = Vec::new();
    for skill in graph.all() {
        let name_tokens = normalize(&skill.name);
        if name_tokens.is_empty() {
            continue;
        }
        let hits = name_tokens
            .iter()
            .filter(|t| tokens.iter().any(|tok| tok == *t))
            .count();
        let confidence = hits as f64 / name_tokens.len() as f64;
        if confidence > 0.0 {
            scored.push(GoalMatch {
                skill_id: skill.id,
                name: skill.name.clone(),
                confidence: (confidence * 100.0).round() / 100.0,
            });
        }
    }
    scored.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap()
            .then(a.name.cmp(&b.name))
    });
    scored.truncate(12);
    let label = scored
        .first()
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "No skills matched".to_string());
    GoalMatchPayload {
        source: Source::Fallback,
        degraded: true,
        label,
        skills: scored,
        note: "deterministic token match over the skill graph".to_string(),
    }
}

fn normalize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string())
        .collect()
}

pub fn skill_names(graph: &SkillGraph) -> HashMap<String, SkillId> {
    graph.all().map(|s| (s.name.to_lowercase(), s.id)).collect()
}
