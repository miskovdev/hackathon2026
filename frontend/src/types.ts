// Types mirroring contract.md exactly (field names, shapes and literals).

export type GoalKind = "role" | "project" | "stack";
export type StepStatus = "pending" | "active" | "done" | "blocked";
export type Source = "llm" | "fallback";

/** GET /api/skills */
export interface SkillNode {
  id: number;
  name: string;
  parent_id: number | null;
}

/** required_skills entries of GET /api/roles */
export interface RequiredSkill {
  skill_id: number;
  name: string;
  required_level: number;
}

/** GET /api/roles */
export interface Role {
  id: number;
  name: string;
  description: string;
  required_skills: RequiredSkill[];
}

/** goal object in POST/PUT body and in the user object */
export interface Goal {
  kind: GoalKind;
  label: string;
  free_text: string;
}

/** skills entries of the user object */
export interface UserSkill {
  skill_id: number;
  name: string;
  level: number;
  years_experience: number;
}

/** user object returned by POST/GET/PUT/DELETE user endpoints */
export interface User {
  id: number;
  name: string;
  goal: Goal;
  skills: UserSkill[];
}

/** missing / insufficient entries of POST /api/users/{id}/gap */
export interface GapItem {
  skill_id: number;
  name: string;
  required_level: number;
  current_level: number;
  reason?: string;
  prerequisite_of?: number;
}

/** covered entries of POST /api/users/{id}/gap */
export interface CoveredItem {
  skill_id: number;
  name: string;
  current_level: number;
}

/** POST /api/users/{id}/gap */
export interface Gap {
  goal: string;
  missing: GapItem[];
  insufficient: GapItem[];
  covered: CoveredItem[];
}

/** path metadata of POST /api/users/{id}/path */
export interface PathMeta {
  id: number;
  user_id: number;
  goal_snapshot: string;
}

/** steps entries of POST /api/users/{id}/path */
export interface PathStep {
  id: number;
  position: number;
  skill_id: number;
  name: string;
  target_level: number;
  status: StepStatus;
  blocked_by: number[];
  reason: string;
}

/** POST /api/users/{id}/path */
export interface PathResult {
  path: PathMeta;
  changes: PathChanges;
  steps: PathStep[];
}

/** changes block of POST /api/users/{id}/steps/{stepId}/complete */
export interface PathChanges {
  newly_active: number[];
  newly_blocked: number[];
  added_steps: number[];
  removed_steps: number[];
  invalidated_steps: number[];
}

/** POST /api/users/{id}/steps/{stepId}/complete */
export interface StepCompleteResult {
  path_id: number;
  completed_step_id: number;
  changes: PathChanges;
  steps: PathStep[];
}

/** resources entries of POST /api/agent/explain */
export interface AgentResource {
  title: string;
  kind: string;
  url: string;
}

/** POST /api/agent/explain */
export interface AgentExplain {
  skill_id: number;
  source: Source;
  degraded: boolean;
  summary: string;
  focus: string[];
  resources: AgentResource[];
  exercise: string;
  note?: string;
}

/** skills entries of POST /api/agent/goal */
export interface GoalMatchSkill {
  skill_id: number;
  name: string;
  confidence: number;
}

/** POST /api/agent/goal */
export interface AgentGoal {
  source: Source;
  degraded: boolean;
  label: string;
  skills: GoalMatchSkill[];
}
