use crate::domain::{
    DomainError, GapItem, GapReport, PathChanges, PathStep, Requirement, Skill, SkillId, StepStatus,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The skill graph as a forest. `parent_id` is the only relation the challenge gives
/// us, so tree depth is what stands in for prerequisites.
#[derive(Clone, Debug)]
pub struct SkillGraph {
    skills: BTreeMap<SkillId, Skill>,
    children: BTreeMap<SkillId, Vec<SkillId>>,
}

impl SkillGraph {
    pub fn new(skills: Vec<Skill>) -> Self {
        let mut skills_map = BTreeMap::new();
        let mut children: BTreeMap<SkillId, Vec<SkillId>> = BTreeMap::new();
        for s in &skills {
            skills_map.insert(s.id, s.clone());
            if let Some(p) = s.parent_id {
                children.entry(p).or_default().push(s.id);
            }
        }
        for list in children.values_mut() {
            list.sort();
        }
        SkillGraph {
            skills: skills_map,
            children,
        }
    }

    pub fn parse(json: &str) -> Result<Self, DomainError> {
        serde_json::from_str(json)
            .map(SkillGraph::new)
            .map_err(|e| DomainError::Storage(format!("skills.json: {e}")))
    }

    pub fn get(&self, id: SkillId) -> Option<&Skill> {
        self.skills.get(&id)
    }

    pub fn has(&self, id: SkillId) -> bool {
        self.skills.contains_key(&id)
    }

    /// The skills this node unlocks, in graph order.
    pub fn children(&self, id: SkillId) -> Vec<SkillId> {
        self.children.get(&id).cloned().unwrap_or_default()
    }

    pub fn name(&self, id: SkillId) -> String {
        self.get(id).map(|s| s.name.clone()).unwrap_or_default()
    }

    pub fn all(&self) -> impl Iterator<Item = &Skill> {
        self.skills.values()
    }

    /// Direct parent first, then upward. Stops at a cycle, which the data must not have.
    pub fn parent_chain(&self, id: SkillId) -> Vec<SkillId> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut current = self.get(id).and_then(|s| s.parent_id);
        while let Some(p) = current {
            if !seen.insert(p) {
                break;
            }
            out.push(p);
            current = self.get(p).and_then(|s| s.parent_id);
        }
        out
    }

    /// Distance from the tree root. Roots are depth 0.
    pub fn depth(&self, id: SkillId) -> usize {
        self.parent_chain(id).len()
    }
}

/// Everything the goal demands, expanded up the tree: a skill that requires PostgreSQL
/// also requires SQL, one level lower per generation.
pub fn requirements(
    graph: &SkillGraph,
    goal_skills: &[(SkillId, u8)],
    goal_label: &str,
) -> Result<BTreeMap<SkillId, Requirement>, DomainError> {
    let mut reqs: BTreeMap<SkillId, Requirement> = BTreeMap::new();
    for (id, level) in goal_skills {
        let skill = graph.get(*id).ok_or(DomainError::SkillNotFound(*id))?;
        insert(
            &mut reqs,
            Requirement {
                skill_id: *id,
                name: skill.name.clone(),
                required_level: *level,
                reason: format!("required by goal {goal_label}"),
                prerequisite_of: None,
            },
        );
    }

    let direct: Vec<(SkillId, u8)> = reqs
        .values()
        .map(|r| (r.skill_id, r.required_level))
        .collect();
    for (id, level) in direct {
        for (generation, ancestor) in graph.parent_chain(id).iter().enumerate() {
            let needed = level.saturating_sub(generation as u8 + 1);
            if needed == 0 {
                continue;
            }
            insert(
                &mut reqs,
                Requirement {
                    skill_id: *ancestor,
                    name: graph.name(*ancestor),
                    required_level: needed,
                    reason: format!("prerequisite of {}", graph.name(id)),
                    prerequisite_of: Some(id),
                },
            );
        }
    }
    Ok(reqs)
}

/// Keeps the strongest requirement for a skill, so an extra skill does not
/// silently lower what the role asks for.
fn insert(map: &mut BTreeMap<SkillId, Requirement>, r: Requirement) {
    match map.get_mut(&r.skill_id) {
        Some(existing) => {
            if r.required_level > existing.required_level {
                existing.required_level = r.required_level;
                existing.reason = r.reason;
                existing.prerequisite_of = r.prerequisite_of;
            }
        }
        None => {
            map.insert(r.skill_id, r);
        }
    }
}

pub fn gap(
    graph: &SkillGraph,
    reqs: &BTreeMap<SkillId, Requirement>,
    levels: &HashMap<SkillId, u8>,
    goal_label: &str,
) -> GapReport {
    let (mut missing, mut insufficient, mut covered) = (Vec::new(), Vec::new(), Vec::new());
    for r in reqs.values() {
        let current = levels.get(&r.skill_id).copied().unwrap_or(0);
        let item = GapItem {
            skill_id: r.skill_id,
            name: graph.name(r.skill_id),
            required_level: r.required_level,
            current_level: current,
            reason: r.reason.clone(),
            prerequisite_of: r.prerequisite_of,
        };
        if current >= r.required_level {
            covered.push(item);
        } else if current > 0 {
            insufficient.push(item);
        } else {
            missing.push(item);
        }
    }
    for list in [&mut missing, &mut insufficient, &mut covered] {
        list.sort_by(|a, b| a.name.cmp(&b.name).then(a.skill_id.cmp(&b.skill_id)));
    }
    GapReport {
        goal: goal_label.to_string(),
        missing,
        insufficient,
        covered,
    }
}

/// The path: every required skill, ordered root-first, prerequisite level first.
pub fn build_path(
    graph: &SkillGraph,
    reqs: &BTreeMap<SkillId, Requirement>,
    levels: &HashMap<SkillId, u8>,
) -> Vec<PathStep> {
    let required_ids: BTreeSet<SkillId> = reqs.keys().copied().collect();
    let mut ordered: Vec<&Requirement> = reqs.values().collect();
    ordered.sort_by(|a, b| {
        graph
            .depth(a.skill_id)
            .cmp(&graph.depth(b.skill_id))
            .then(a.required_level.cmp(&b.required_level))
            .then(a.name.cmp(&b.name))
            .then(a.skill_id.cmp(&b.skill_id))
    });

    let mut steps = Vec::new();
    for (index, r) in ordered.iter().enumerate() {
        let current = levels.get(&r.skill_id).copied().unwrap_or(0);
        let in_path_prereqs: Vec<SkillId> = graph
            .parent_chain(r.skill_id)
            .into_iter()
            .filter(|p| required_ids.contains(p))
            .collect();
        let unmet: Vec<SkillId> = in_path_prereqs
            .iter()
            .filter(|p| {
                let need = reqs.get(p).map(|q| q.required_level).unwrap_or(1);
                levels.get(p).copied().unwrap_or(0) < need
            })
            .copied()
            .collect();

        let (status, blocked_by, reason) = if current >= r.required_level {
            (StepStatus::Done, Vec::new(), r.reason.clone())
        } else if let Some(missing) = outside_prerequisite(graph, r.skill_id, &required_ids, levels)
        {
            (
                StepStatus::Blocked,
                vec![missing],
                format!(
                    "{} is a prerequisite of {} and is not part of your path",
                    graph.name(missing),
                    r.name
                ),
            )
        } else if unmet.is_empty() {
            (StepStatus::Active, Vec::new(), r.reason.clone())
        } else {
            (StepStatus::Pending, unmet, r.reason.clone())
        };

        steps.push(PathStep {
            id: 0,
            position: index + 1,
            skill_id: r.skill_id,
            name: r.name.clone(),
            target_level: r.required_level,
            status,
            blocked_by,
            reason,
        });
    }
    steps
}

/// A step is blocked when a prerequisite the graph demands sits outside the path and
/// the user has nothing on it. That is what "the path changed underneath you" looks like.
fn outside_prerequisite(
    graph: &SkillGraph,
    id: SkillId,
    required_ids: &BTreeSet<SkillId>,
    levels: &HashMap<SkillId, u8>,
) -> Option<SkillId> {
    for parent in graph.parent_chain(id) {
        if required_ids.contains(&parent) {
            return None;
        }
        if levels.get(&parent).copied().unwrap_or(0) == 0 {
            return Some(parent);
        }
    }
    None
}

pub fn diff(old: &[PathStep], new: &[PathStep]) -> PathChanges {
    let old_status: HashMap<SkillId, StepStatus> =
        old.iter().map(|s| (s.skill_id, s.status)).collect();
    let new_status: HashMap<SkillId, StepStatus> =
        new.iter().map(|s| (s.skill_id, s.status)).collect();

    let mut changes = PathChanges::default();
    for (id, status) in &new_status {
        let previous = old_status.get(id);
        if previous.is_none() {
            changes.added_steps.push(*id);
        }
        if *status == StepStatus::Active && previous != Some(&StepStatus::Active) {
            changes.newly_active.push(*id);
        }
        if *status == StepStatus::Blocked && previous != Some(&StepStatus::Blocked) {
            changes.newly_blocked.push(*id);
        }
    }
    for (id, status) in &old_status {
        if !new_status.contains_key(id) {
            changes.removed_steps.push(*id);
        }
        if *status == StepStatus::Done && new_status.get(id) != Some(&StepStatus::Done) {
            changes.invalidated_steps.push(*id);
        }
    }
    for list in [
        &mut changes.added_steps,
        &mut changes.removed_steps,
        &mut changes.newly_active,
        &mut changes.newly_blocked,
        &mut changes.invalidated_steps,
    ] {
        list.sort_unstable();
    }
    changes
}

pub fn status_str(status: StepStatus) -> &'static str {
    match status {
        StepStatus::Pending => "pending",
        StepStatus::Active => "active",
        StepStatus::Done => "done",
        StepStatus::Blocked => "blocked",
    }
}

pub fn status_from_str(s: &str) -> StepStatus {
    match s {
        "pending" => StepStatus::Pending,
        "active" => StepStatus::Active,
        "done" => StepStatus::Done,
        _ => StepStatus::Blocked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny forest: SQL(92) -> PostgreSQL(14); JavaScript(7) -> TypeScript(26).
    fn graph() -> SkillGraph {
        SkillGraph::new(vec![
            Skill {
                id: 92,
                name: "SQL".to_string(),
                parent_id: None,
            },
            Skill {
                id: 14,
                name: "PostgreSQL".to_string(),
                parent_id: Some(92),
            },
            Skill {
                id: 7,
                name: "JavaScript".to_string(),
                parent_id: None,
            },
            Skill {
                id: 26,
                name: "TypeScript".to_string(),
                parent_id: Some(7),
            },
        ])
    }

    #[test]
    fn parent_chain_is_direct_parent_first() {
        let g = graph();
        assert_eq!(g.parent_chain(14), vec![92]);
        assert_eq!(g.parent_chain(92), Vec::<SkillId>::new());
    }

    #[test]
    fn requirements_pull_in_prerequisites_one_level_lower() {
        let g = graph();
        let reqs = requirements(&g, &[(14, 4)], "Data Engineer").unwrap();
        assert_eq!(reqs[&14].required_level, 4);
        assert_eq!(reqs[&92].required_level, 3);
        assert!(reqs[&92].reason.contains("prerequisite of PostgreSQL"));
    }

    #[test]
    fn requirement_never_drops_below_the_strongest_demand() {
        let g = graph();
        let reqs = requirements(&g, &[(14, 4), (92, 5)], "goal").unwrap();
        assert_eq!(reqs[&92].required_level, 5);
    }

    #[test]
    fn gap_sorts_into_three_buckets() {
        let g = graph();
        let reqs = requirements(&g, &[(14, 4), (26, 4)], "goal").unwrap();
        let levels = HashMap::from([(92u64 as i64, 3u8), (7, 2)]);
        let report = gap(&g, &reqs, &levels, "Data Engineer");
        assert_eq!(report.missing.len(), 2); // PostgreSQL, TypeScript
        assert_eq!(report.insufficient.len(), 1); // JavaScript
        assert_eq!(report.covered.len(), 1); // SQL
        assert_eq!(report.covered[0].skill_id, 92);
    }

    #[test]
    fn path_orders_parents_before_children() {
        let g = graph();
        let reqs = requirements(&g, &[(14, 4), (26, 4)], "goal").unwrap();
        let levels = HashMap::new();
        let steps = build_path(&g, &reqs, &levels);
        assert_eq!(steps[0].skill_id, 7);
        assert_eq!(steps[1].skill_id, 92);
        assert_eq!(steps[2].skill_id, 14);
        assert_eq!(steps[2].status, StepStatus::Pending);
        assert_eq!(steps[2].blocked_by, vec![92]);
    }

    #[test]
    fn completing_a_prerequisite_unblocks_the_child() {
        let g = graph();
        let reqs = requirements(&g, &[(14, 4)], "goal").unwrap();
        let before = build_path(&g, &reqs, &HashMap::new());
        let after_levels = HashMap::from([(92i64, 3u8)]);
        let after = build_path(&g, &reqs, &after_levels);
        let changes = diff(&before, &after);
        assert!(changes.newly_active.contains(&14));
        assert_eq!(
            after.iter().find(|s| s.skill_id == 92).unwrap().status,
            StepStatus::Done
        );
    }

    #[test]
    fn a_step_is_blocked_when_a_graph_prerequisite_is_not_in_the_path() {
        let g = graph();
        // PostgreSQL is required, SQL is not in the goal and the user has nothing.
        let mut reqs = BTreeMap::new();
        reqs.insert(
            14,
            Requirement {
                skill_id: 14,
                name: "PostgreSQL".to_string(),
                required_level: 4,
                reason: "required by goal".to_string(),
                prerequisite_of: None,
            },
        );
        let steps = build_path(&g, &reqs, &HashMap::new());
        assert_eq!(steps[0].status, StepStatus::Blocked);
        assert_eq!(steps[0].blocked_by, vec![92]);
    }

    #[test]
    fn removing_a_step_shows_up_in_the_diff() {
        let g = graph();
        let reqs = requirements(&g, &[(14, 4), (26, 4)], "goal").unwrap();
        let levels = HashMap::from([(92i64, 3u8)]);
        let before = build_path(&g, &reqs, &levels);
        let only_db = requirements(&g, &[(14, 4)], "goal").unwrap();
        let after = build_path(&g, &only_db, &levels);
        let changes = diff(&before, &after);
        assert!(changes.removed_steps.contains(&26));
        assert!(changes.removed_steps.contains(&7));
    }
}
