import type {
  AgentExplain,
  AgentGoal,
  Gap,
  Goal,
  PathResult,
  Role,
  SkillNode,
  StepCompleteResult,
  User,
} from "./types";

/** Error thrown when the backend answers with the { error: { code, message } } envelope. */
export class ApiError extends Error {
  code: string;
  status: number;

  constructor(code: string, message: string, status: number) {
    super(message);
    this.name = "ApiError";
    this.code = code;
    this.status = status;
  }
}

interface ErrorEnvelope {
  error?: { code?: string; message?: string };
}

/** Human-readable one-liner for the inline UI error display. */
export function formatError(error: unknown): string {
  if (error instanceof ApiError) {
    return error.status > 0 ? `${error.code} (${error.status}): ${error.message}` : `${error.code}: ${error.message}`;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return String(error);
}

/**
 * The single fetch wrapper: JSON in, JSON out, typed.
 * Decodes the contract's error envelope into a thrown ApiError.
 */
export async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  let response: Response;
  try {
    response = await fetch(path, {
      method,
      headers: body === undefined ? { Accept: "application/json" } : { Accept: "application/json", "Content-Type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch (cause) {
    throw new ApiError("network_error", `Cannot reach the backend: ${(cause as Error).message}`, 0);
  }

  const text = await response.text();
  let parsed: unknown = null;
  if (text.length > 0) {
    try {
      parsed = JSON.parse(text);
    } catch {
      parsed = null;
    }
  }

  if (!response.ok) {
    const detail = (parsed as ErrorEnvelope | null)?.error;
    throw new ApiError(
      detail?.code ?? `http_${response.status}`,
      detail?.message ?? (text.length > 0 ? text : `Request failed with status ${response.status}`),
      response.status,
    );
  }

  return parsed as T;
}

/** Typed wrappers, one per contract endpoint. */
export const api = {
  listSkills: () => request<SkillNode[]>("GET", "/api/skills"),
  listRoles: () => request<Role[]>("GET", "/api/roles"),
  listUsers: () => request<User[]>("GET", "/api/users"),
  getUser: (userId: number) => request<User>("GET", `/api/users/${userId}`),
  createUser: (name: string, goal: Goal) => request<User>("POST", "/api/users", { name, goal }),
  setGoal: (userId: number, goal: Goal) => request<User>("PUT", `/api/users/${userId}/goal`, goal),
  setSkill: (userId: number, skillId: number, level: number, yearsExperience: number) =>
    request<User>("PUT", `/api/users/${userId}/skills`, { skill_id: skillId, level, years_experience: yearsExperience }),
  removeSkill: (userId: number, skillId: number) => request<User>("DELETE", `/api/users/${userId}/skills/${skillId}`),
  addExtra: (userId: number, skillId: number, level: number) =>
    request<User>("POST", `/api/users/${userId}/extras`, { skill_id: skillId, level }),
  removeExtra: (userId: number, skillId: number) => request<User>("DELETE", `/api/users/${userId}/extras/${skillId}`),
  analyzeGap: (userId: number) => request<Gap>("POST", `/api/users/${userId}/gap`),
  buildPath: (userId: number) => request<PathResult>("POST", `/api/users/${userId}/path`),
  completeStep: (userId: number, stepId: number) =>
    request<StepCompleteResult>("POST", `/api/users/${userId}/steps/${stepId}/complete`),
  explain: (userId: number, skillId: number, stepId: number) =>
    request<AgentExplain>("POST", "/api/agent/explain", { user_id: userId, skill_id: skillId, step_id: stepId }),
  matchGoal: (text: string) => request<AgentGoal>("POST", "/api/agent/goal", { text }),
};
