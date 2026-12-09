// Thin fetch wrapper over contract.md. Every call goes through request(); the
// UI never invents an endpoint. Errors arrive as { error: { code, message } }.
const Api = (function () {
  function request(method, path, body) {
    const opts = { method };
    if (body !== undefined) {
      opts.headers = { "Content-Type": "application/json" };
      opts.body = JSON.stringify(body);
    }
    return fetch(path, opts).then(async (res) => {
      let data = null;
      const text = await res.text();
      if (text) {
        try {
          data = JSON.parse(text);
        } catch (_) {
          /* non-JSON body, handled below */
        }
      }
      if (!res.ok) {
        const err = new Error(
          data && data.error ? data.error.message : `Request failed (${res.status})`
        );
        err.code = data && data.error ? data.error.code : "unknown";
        throw err;
      }
      return data;
    });
  }

  return {
    health: () => request("GET", "/api/health"),
    skills: () => request("GET", "/api/skills"),
    roles: () => request("GET", "/api/roles"),
    users: () => request("GET", "/api/users"),
    user: (id) => request("GET", `/api/users/${id}`),
    createUser: (name, goal) => request("POST", "/api/users", { name, goal }),
    putSkill: (id, skill_id, level, years_experience) =>
      request("PUT", `/api/users/${id}/skills`, { skill_id, level, years_experience }),
    deleteSkill: (id, skill_id) => request("DELETE", `/api/users/${id}/skills/${skill_id}`),
    putGoal: (id, kind, label, free_text) =>
      request("PUT", `/api/users/${id}/goal`, { kind, label, free_text }),
    addExtra: (id, skill_id, level) =>
      request("POST", `/api/users/${id}/extras`, { skill_id, level }),
    removeExtra: (id, skill_id) => request("DELETE", `/api/users/${id}/extras/${skill_id}`),
    gap: (id) => request("POST", `/api/users/${id}/gap`),
    path: (id) => request("POST", `/api/users/${id}/path`),
    complete: (id, step_id) => request("POST", `/api/users/${id}/steps/${step_id}/complete`),
    explain: (user_id, skill_id, step_id) =>
      request("POST", "/api/agent/explain", { user_id, skill_id, step_id }),
    goal: (text) => request("POST", "/api/agent/goal", { text }),
  };
})();
