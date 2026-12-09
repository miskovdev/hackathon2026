// The demo UI. State lives in the Rust service; this file keeps only what the
// contract exposes, plus two view-local preferences (active profile, theme).
// Everything runs through Api (js/api.js), which knows only contract.md endpoints.
(function () {
  const state = {
    users: [],
    userId: null,
    profile: null,
    roles: [],
    graph: [],
    gap: null,
    pathResp: null,
    goalMatch: null,
    coach: null,
    extras: {},          // user id -> [{skill_id, level}], session bookkeeping
    goalFilter: "all",
    playlistIdx: 0,
    health: null,
  };

  const $ = (s) => document.querySelector(s);
  const esc = (s) =>
    String(s).replace(/[&<>"']/g, (c) =>
      ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c])
    );
  const skillName = (id) =>
    (state.graph.find((s) => s.id === id) || { name: `#${id}` }).name;
  const LEVELS = [1, 2, 3, 4, 5];

  const spinner = '<div class="loading"><span class="spin"></span>loading…</div>';

  // ---------- boot ----------

  document.addEventListener("DOMContentLoaded", () => {
    bindEvents();
    loadTheme();
    boot();
  });

  async function boot() {
    try {
      state.health = await Api.health();
      renderHealthChip();
      state.graph = await Api.skills();
      fillDatalist();
      state.roles = await Api.roles();
      state.users = await Api.users();
      const saved = parseInt(localStorage.getItem("beyond.ui.user") || "0", 10);
      const target = state.users.find((u) => u.id === saved) || state.users[0];
      if (target) {
        state.userId = target.id;
        await loadUser();
      } else {
        renderAll();
      }
    } catch (e) {
      state.health = null;
      $("#offlineBanner").classList.remove("hidden");
      $("#healthChip").className = "chip offline";
      $("#healthChip").textContent = "service offline";
    }
  }

  async function loadUser() {
    state.profile = await Api.user(state.userId);
    state.extras[state.userId] = loadExtras();
    await runGap();
    await runPath();
    renderAll();
  }

  const extrasEl = () => $("#extrasChips");
  function loadExtras() {
    try {
      const all = JSON.parse(localStorage.getItem("beyond.ui.extras") || "{}");
      return all[state.userId] || [];
    } catch (_) {
      return [];
    }
  }
  function saveExtras() {
    const all = JSON.parse(localStorage.getItem("beyond.ui.extras") || "{}");
    all[state.userId] = state.extras[state.userId] || [];
    localStorage.setItem("beyond.ui.extras", JSON.stringify(all));
  }

  function fillDatalist() {
    $("#skillOptions").innerHTML = state.graph
      .map((s) => `<option value="${esc(s.name)}">`)
      .join("");
  }

  // ---------- api orchestration ----------

  async function runGap() {
    $("#gapBuckets").innerHTML = spinner;
    state.gap = await Api.gap(state.userId);
    renderGap();
  }

  async function runPath() {
    $("#pathSteps").innerHTML = spinner;
    state.pathResp = await Api.path(state.userId);
    renderPath();
    renderCoachSteps();
  }

  // Every mutation refreshes the dependent sections through the API,
  // so the UI never computes anything the service does not.
  async function mutate(fn) {
    try {
      const reply = await fn();
      clearError();
      if (state.userId) {
        state.profile = reply && reply.skills ? reply : await Api.user(state.userId);
        await runGap();
        await runPath();
        renderProfile();
        renderTopLine();
        renderKit();
      }
    } catch (e) {
      showError(e);
    }
  }

  // ---------- events ----------

  function bindEvents() {
    $("#prefillBtn").addEventListener("click", prefill);
    $("#newUserBtn").addEventListener("click", () => {
      $("#goalText").focus();
      $("#who").scrollIntoView({ behavior: "smooth" });
    });
    $("#themeBtn").addEventListener("click", toggleTheme);

    $("#askGoalBtn").addEventListener("click", askGoal);
    $("#createUserBtn").addEventListener("click", createFromGoal);

    $("#goalForm").addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const kind = $("#goalKind").value;
      const label = $("#goalLabel").value.trim();
      const free = $("#goalFree").value.trim();
      if (!label) return showError(new Error("Goal label must not be empty."));
      await mutate(() => Api.putGoal(state.userId, kind, label, free));
      scrollTo("#gap");
    });

    $("#addSkillForm").addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const name = $("#skillSearch").value.trim().toLowerCase();
      const skill = state.graph.find((s) => s.name.toLowerCase() === name);
      if (!skill) return showError(new Error(`"${$("#skillSearch").value.trim()}" is not in the skill graph.`));
      const level = parseInt($("#skillLevel").value, 10);
      const years = parseFloat($("#skillYears").value) || 0;
      await mutate(() => Api.putSkill(state.userId, skill.id, level, years));
    });

    $("#extraForm").addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const name = $("#extraSearch").value.trim().toLowerCase();
      const skill = state.graph.find((s) => s.name.toLowerCase() === name);
      if (!skill) return showError(new Error(`"${$("#extraSearch").value.trim()}" is not in the skill graph.`));
      const level = parseInt($("#extraLevel").value, 10);
      const saved = state.extras[state.userId] || [];
      const exists = saved.find((x) => x.skill_id === skill.id);
      if (exists) exists.level = level;
      else saved.push({ skill_id: skill.id, level });
      state.extras[state.userId] = saved;
      saveExtras();
      await mutate(() => Api.addExtra(state.userId, skill.id, level));
    });

    $("#recomputeBtn").addEventListener("click", async () => {
      try {
        await runPath();
        clearError();
      } catch (e) {
        showError(e);
      }
    });

    $("#askCoachBtn").addEventListener("click", askCoach);

    $("#goalFilter").addEventListener("click", (ev) => {
      const btn = ev.target.closest("[data-filter]");
      if (!btn) return;
      state.goalFilter = btn.dataset.filter;
      [...$("#goalFilter").children].forEach((b) =>
        b.classList.toggle("active", b === btn)
      );
      renderRoles();
    });

    // delegated: role apply, complete step, extras remove, skill row edits,
    // user chips, coach playlist chips
    $("#roleGrid").addEventListener("click", async (ev) => {
      const btn = ev.target.closest("[data-role]");
      if (!btn) return;
      await mutate(() => Api.putGoal(state.userId, "role", btn.dataset.role, ""));
      scrollTo("#gap");
    });

    $("#pathSteps").addEventListener("click", async (ev) => {
      const btn = ev.target.closest("[data-complete]");
      if (!btn) return;
      const stepId = parseInt(btn.dataset.complete, 10);
      btn.disabled = true;
      try {
        const rep = await Api.complete(state.userId, stepId);
        state.pathResp = {
          path: { id: rep.path_id, user_id: state.userId, goal_snapshot: state.profile.goal.label },
          changes: rep.changes,
          steps: rep.steps,
        };
        state.profile = await Api.user(state.userId);
        clearError();
        renderPath();
        renderGapLive();
        renderProfile();
        renderCoachSteps();
        renderKit();
        renderTopLine();
      } catch (e) {
        showError(e);
        btn.disabled = false;
      }
    });

    $("#extrasChips").addEventListener("click", async (ev) => {
      const btn = ev.target.closest("[data-extra]");
      if (!btn) return;
      const sid = parseInt(btn.dataset.extra, 10);
      state.extras[state.userId] = (state.extras[state.userId] || []).filter(
        (x) => x.skill_id !== sid
      );
      saveExtras();
      await mutate(() => Api.removeExtra(state.userId, sid));
    });

    $("#skillTable").addEventListener("change", async (ev) => {
      const row = ev.target.closest("[data-skill]");
      if (!row) return;
      const sid = parseInt(row.dataset.skill, 10);
      const level = parseInt(row.querySelector("[data-level]").value, 10);
      const years = parseFloat(row.querySelector("[data-years]").value) || 0;
      await mutate(() => Api.putSkill(state.userId, sid, level, years));
    });

    $("#skillTable").addEventListener("click", async (ev) => {
      const btn = ev.target.closest("[data-remove]");
      if (!btn) return;
      const sid = parseInt(btn.dataset.remove, 10);
      await mutate(() => Api.deleteSkill(state.userId, sid));
    });

    $("#userChips").addEventListener("click", async (ev) => {
      const chip = ev.target.closest("[data-user]");
      if (!chip) return;
      state.userId = parseInt(chip.dataset.user, 10);
      localStorage.setItem("beyond.ui.user", String(state.userId));
      try {
        await loadUser();
        clearError();
      } catch (e) {
        showError(e);
      }
    });

    $("#playlistChips").addEventListener("click", (ev) => {
      const btn = ev.target.closest("[data-playlist]");
      if (!btn) return;
      state.playlistIdx = parseInt(btn.dataset.playlist, 10);
      renderKit();
    });

    // active nav highlight
    const links = [...document.querySelectorAll(".nav-link")];
    const sections = links.map((a) => document.querySelector(a.getAttribute("href")));
    const io = new IntersectionObserver(
      (entries) => {
        for (const en of entries) {
          if (en.isIntersecting) {
            links.forEach((a) =>
              a.classList.toggle("active", a.getAttribute("href") === "#" + en.target.id)
            );
          }
        }
      },
      { rootMargin: "-40% 0px -55% 0px" }
    );
    sections.forEach((s) => io.observe(s));
  }

  // ---------- agent actions ----------

  async function askGoal() {
    const text = $("#goalText").value.trim();
    if (!text) return;
    $("#agentGoal").innerHTML = spinner;
    try {
      state.goalMatch = await Api.goal(text);
      renderAgentGoal();
    } catch (e) {
      showError(e);
    }
  }

  async function createFromGoal() {
    const text = $("#goalText").value.trim();
    const name = $("#newName").value.trim() || "New learner";
    if (!text) return showError(new Error("Write the goal first."));
    try {
      const user = await Api.createUser(name, { kind: "role", label: text, free_text: text });
      state.userId = user.id;
      localStorage.setItem("beyond.ui.user", String(user.id));
      state.users = await Api.users();
      await loadUser();
      clearError();
      scrollTo("#goal");
    } catch (e) {
      showError(e);
    }
  }

  async function askCoach() {
    const sel = $("#coachStep");
    const opt = sel.selectedOptions[0];
    if (!opt || !opt.value) return;
    const [skillId, stepId] = opt.value.split(":").map((x) => parseInt(x, 10));
    $("#coachBody").innerHTML = spinner;
    try {
      state.coach = await Api.explain(state.userId, skillId, stepId);
      renderCoach();
    } catch (e) {
      showError(e);
    }
  }

  // ---------- prefill demo ----------

  async function prefill() {
    if (!state.health) return showError(new Error("The service is offline — start it first."));
    $("#prefillBtn").disabled = true;
    $("#prefillBtn").textContent = "Prefilling…";
    try {
      // Alex: frontend profile moving vertical into senior backend.
      const alex = await Api.createUser("Alex", {
        kind: "role",
        label: "Frontend Engineer",
        free_text: "",
      });
      const alexSkills = [
        [7, 4, 4],   // JavaScript
        [26, 3, 2],  // TypeScript
        [10, 4, 3],  // Vue.js
        [22, 3, 4],  // CSS
        [21, 4, 5],  // HTML
        [233, 3, 3], // Git
      ];
      for (const [sid, lvl, yrs] of alexSkills) {
        await Api.putSkill(alex.id, sid, lvl, yrs);
      }
      await Api.putGoal(alex.id, "role", "Senior Backend Engineer", "");

      // Sam: backend profile moving horizontal into AI.
      const sam = await Api.createUser("Sam", {
        kind: "role",
        label: "Senior Backend Engineer",
        free_text: "",
      });
      const samSkills = [
        [75, 3, 3],  // Python
        [92, 4, 5],  // SQL
        [14, 3, 3],  // PostgreSQL
        [221, 3, 2], // API
        [377, 3, 3], // REST API
      ];
      for (const [sid, lvl, yrs] of samSkills) {
        await Api.putSkill(sam.id, sid, lvl, yrs);
      }
      await Api.putGoal(sam.id, "role", "AI Engineer", "");

      state.users = await Api.users();
      state.userId = alex.id;
      localStorage.setItem("beyond.ui.user", String(alex.id));
      await loadUser();
      scrollTo("#goal");
    } catch (e) {
      showError(e);
    } finally {
      $("#prefillBtn").disabled = false;
      $("#prefillBtn").textContent = "Prefill demo data";
    }
  }

  // ---------- rendering ----------

  function renderAll() {
    renderTopLine();
    renderUsers();
    renderRoles();
    renderProfile();
    renderGap();
    renderPath();
    renderCoachSteps();
    renderCoach();
    renderKit();
  }

  function renderTopLine() {
    const p = state.profile;
    const line = $("#goalline");
    if (!p) {
      line.textContent = "No profile selected — create one below, or prefill the demo.";
      return;
    }
    const done = state.pathResp ? state.pathResp.steps.filter((s) => s.status === "done").length : 0;
    const total = state.pathResp ? state.pathResp.steps.length : 0;
    line.innerHTML =
      `<strong>${esc(p.name)}</strong> · goal: <strong>${esc(p.goal.label)}</strong>` +
      ` <span class="muted">(${esc(p.goal.kind)})</span>` +
      (total ? ` · path ${done}/${total} done` : "");
  }

  function renderUsers() {
    const box = $("#userChips");
    if (!state.users.length) {
      box.innerHTML = '<div class="muted">No profiles yet.</div>';
      return;
    }
    box.innerHTML = state.users
      .map(
        (u) =>
          `<button class="chip uchip ${u.id === state.userId ? "active" : ""}" data-user="${u.id}">${esc(u.name)}</button>`
      )
      .join("");
  }

  // Lanes the user already works in: the theme of each of their skills,
  // resolved up the graph, so SQL counts as backend.
  function laneThemes() {
    if (!state.profile) return [];
    const out = new Set();
    for (const s of state.profile.skills) {
      const theme = CONTENT.themesFor("", [{ skill_id: s.skill_id }], state.graph)[0];
      if (theme) out.add(theme);
    }
    return [...out];
  }

  function renderRoles() {
    const grid = $("#roleGrid");
    if (!state.roles.length) {
      grid.innerHTML = '<div class="muted">Roles come from the service; start it first.</div>';
      return;
    }
    const lanes = laneThemes();
    const cards = state.roles
      .filter((r) => {
        const t = CONTENT.roleTheme(r.name);
        if (state.goalFilter === "all" || !t || !lanes.length) return true;
        return state.goalFilter === "vertical" ? lanes.includes(t) : !lanes.includes(t);
      })
      .map((r) => {
        const t = CONTENT.roleTheme(r.name);
        const max = Math.max(...r.required_skills.map((s) => s.required_level));
        const top = r.required_skills.slice(0, 4).map((s) => s.name);
        return `<div class="role-card">
          <div class="role-head">
            <div class="role-name">${esc(r.name)}</div>
            ${t ? `<span class="badge theme">${esc(CONTENT.themeLabel(t))}</span>` : ""}
            <span class="badge">up to L${max}</span>
          </div>
          <p class="role-desc">${esc(r.description)}</p>
          <div class="chips-row">${top.map((n) => `<span class="chip mini">${esc(n)}</span>`).join("")}
            ${r.required_skills.length > 4 ? `<span class="chip mini">+${r.required_skills.length - 4}</span>` : ""}</div>
          <button class="btn small" data-role="${esc(r.name)}">Apply as goal</button>
        </div>`;
      })
      .join("");
    grid.innerHTML = cards || '<div class="muted">No role matches this filter — try All.</div>';
  }

  function renderProfile() {
    const box = $("#skillTable");
    if (!state.profile) {
      box.innerHTML = '<div class="muted">Pick or create a profile to manage its skills.</div>';
      return;
    }
    if (!state.profile.skills.length) {
      box.innerHTML = '<div class="muted">No skills yet — add one above, or prefill the demo.</div>';
      return;
    }
    box.innerHTML = state.profile.skills
      .map(
        (s) => `<div class="skill-row" data-skill="${s.skill_id}">
          <div class="skill-name">${esc(s.name)}</div>
          <label class="lv">Level
            <select data-level>${LEVELS.map((l) => `<option ${l === s.level ? "selected" : ""}>${l}</option>`).join("")}</select>
          </label>
          <label class="yr">Years
            <input data-years type="number" min="0" max="40" step="0.5" value="${s.years_experience}" />
          </label>
          <button class="btn tiny ghost" data-remove="${s.skill_id}">Remove</button>
        </div>`
      )
      .join("");
  }

  function renderGap() {
    const box = $("#gapBuckets");
    if (!state.gap) {
      box.innerHTML = '<div class="muted">Gap runs when a profile is selected.</div>';
    } else {
      const bucket = (title, cls, items, detail) =>
        `<div class="bucket ${cls}">
          <div class="bucket-head"><span>${title}</span><span class="count">${items.length}</span></div>
          ${items
            .map(
              (g) => `<div class="gap-item">
                <div class="gap-name">${esc(g.name)}</div>
                <div class="gap-detail">${detail(g)}</div>
                <div class="gap-reason">${esc(g.reason)}${g.prerequisite_of ? ` → for ${esc(skillName(g.prerequisite_of))}` : ""}</div>
              </div>`
            )
            .join("")}
        </div>`;
      box.innerHTML =
        bucket("Missing", "miss", state.gap.missing, (g) => `needs L${g.required_level} · you at L${g.current_level}`) +
        bucket("Insufficient", "ins", state.gap.insufficient, (g) => `needs L${g.required_level} · you at L${g.current_level}`) +
        bucket("Covered", "cov", state.gap.covered, (g) => `at L${g.current_level}`);
    }
    renderExtras();
  }

  function renderGapLive() {
    // after a completion, refresh the gap without a full rerender pass
    runGap();
  }

  function renderExtras() {
    const list = state.extras[state.userId] || [];
    $("#extrasChips").innerHTML = list.length
      ? list
          .map(
            (x) => `<span class="chip extra">${esc(skillName(x.skill_id))} L${x.level}
              <button class="x" data-extra="${x.skill_id}" title="Remove extra">×</button></span>`
          )
          .join("")
      : '<span class="muted">None. Add one and the path recomputes with a diff.</span>';
  }

  const STATUS_LABEL = { active: "active", pending: "pending", blocked: "blocked", done: "done" };

  function renderPath() {
    const list = $("#pathSteps");
    const bar = $("#pathProgress");
    const diff = $("#pathDiff");
    const meta = $("#pathMeta");
    if (!state.pathResp) {
      list.innerHTML = '<li class="muted">The path is computed by the service when a profile is selected.</li>';
      bar.innerHTML = "";
      diff.innerHTML = "";
      meta.textContent = "";
      return;
    }
    const steps = state.pathResp.steps;
    const done = steps.filter((s) => s.status === "done").length;
    bar.innerHTML = `<div class="bar"><div class="fill" style="width:${steps.length ? Math.round((done / steps.length) * 100) : 0}%"></div></div>
      <span class="muted">${done}/${steps.length} steps done</span>`;
    meta.textContent = `path #${state.pathResp.path.id} · goal snapshot “${state.pathResp.path.goal_snapshot}”`;

    // the diff against the previous path
    const ch = state.pathResp.changes;
    const chipFor = (id) => skillName(id);
    const groups = [
      ["newly active", ch.newly_active, "ok"],
      ["added", ch.added_steps, "ok"],
      ["invalidated", ch.invalidated_steps, "warn"],
      ["newly blocked", ch.newly_blocked, "bad"],
      ["removed", ch.removed_steps, "bad"],
    ];
    const total = groups.reduce((n, g) => n + g[1].length, 0);
    diff.innerHTML = total
      ? `<div class="diff-head">What just moved:</div>` +
        groups
          .filter((g) => g[1].length)
          .map(
            (g) =>
              `<div class="diff-row ${g[2]}"><span class="diff-label">${g[0]}</span>
               ${g[1].map((id) => `<span class="chip mini">${esc(chipFor(id))}</span>`).join("")}</div>`
          )
          .join("")
      : "";

    list.innerHTML = steps
      .map(
        (s) => `<li class="step ${s.status}">
          <span class="pos">${s.position}</span>
          <div class="step-body">
            <div class="step-name">${esc(s.name)}
              <span class="pill ${s.status}">${STATUS_LABEL[s.status]}</span>
              <span class="badge">target L${s.target_level}</span>
            </div>
            <div class="step-reason">${esc(s.reason)}${s.blocked_by.length ? ` · blocked by ${s.blocked_by.map(skillName).join(", ")}` : ""}</div>
          </div>
          ${s.status === "active" ? `<button class="btn small primary" data-complete="${s.id}">Mark done</button>` : ""}
        </li>`
      )
      .join("") || '<li class="muted">Nothing left to learn for this goal — path is empty.</li>';
  }

  function renderCoachSteps() {
    const sel = $("#coachStep");
    const steps = (state.pathResp ? state.pathResp.steps : []).filter(
      (s) => s.status === "active" || s.status === "pending"
    );
    sel.innerHTML = steps.length
      ? steps
          .map(
            (s) =>
              `<option value="${s.skill_id}:${s.id}">${s.position}. ${esc(s.name)} → L${s.target_level}</option>`
          )
          .join("")
      : '<option value="">No open steps — path is done</option>';
  }

  function renderCoach() {
    const box = $("#coachBody");
    if (!state.coach) {
      box.innerHTML = '<div class="muted">Pick a step and ask — the answer shows source and degradation.</div>';
      return;
    }
    const c = state.coach;
    const badge = c.source === "llm"
      ? '<span class="badge ok">source: llm</span>'
      : '<span class="badge warn">source: fallback</span>';
    box.innerHTML =
      `<div class="coach-head">${badge}${c.degraded ? '<span class="badge bad">degraded</span>' : ""}</div>
       ${c.degraded ? `<div class="banner degraded">The model call failed, so this is the deterministic graph answer.<br><span class="muted">${esc(c.note)}</span></div>` : ""}
       <p class="coach-summary">${esc(c.summary)}</p>
       <div class="chips-row">${c.focus.map((f) => `<span class="chip">${esc(f)}</span>`).join("")}</div>
       <ul class="link-list">
         ${c.resources.map((r) => `<li><a href="${esc(r.url)}" target="_blank" rel="noopener">${esc(r.title)}</a> <span class="badge mini">${esc(r.kind)}</span></li>`).join("")}
       </ul>
       <div class="coach-exercise"><strong>Exercise:</strong> ${esc(c.exercise)}</div>`;
  }

  function renderAgentGoal() {
    const box = $("#agentGoal");
    const g = state.goalMatch;
    if (!g) return;
    const badge = g.source === "llm"
      ? '<span class="badge ok">source: llm</span>'
      : '<span class="badge warn">source: fallback</span>';
    box.innerHTML =
      `<div class="coach-head">${badge}${g.degraded ? '<span class="badge bad">degraded</span>' : ""}
        <span class="goal-label">→ ${esc(g.label)}</span></div>
       ${g.degraded ? `<div class="banner degraded"><span class="muted">${esc(g.note)}</span></div>` : ""}
       <div class="chips-row">${g.skills
         .map((m) => `<span class="chip">${esc(m.name)} <span class="muted">${Math.round(m.confidence * 100)}%</span></span>`)
         .join("")}</div>
       <div class="row">
         ${state.userId ? `<button class="btn small primary" id="applyAgentGoal">Apply as goal to the selected profile</button>` : ""}
       </div>`;
    const apply = $("#applyAgentGoal");
    if (apply) {
      apply.addEventListener("click", async () => {
        await mutate(() =>
          Api.putGoal(state.userId, "role", g.label, $("#goalText").value.trim())
        );
        scrollTo("#gap");
      });
    }
  }

  function renderKit() {
    const steps = state.pathResp ? state.pathResp.steps : [];
    const goalLabel = state.profile ? state.profile.goal.label : "";
    const themes = CONTENT.themesFor(goalLabel, steps, state.graph);
    const header = $("#kitHeader");
    if (!themes.length) {
      header.textContent = "Pick a goal and build a path — the study kit fills in with the matching lane.";
      $("#kitVideos").innerHTML = $("#kitMovies").innerHTML = $("#kitArticles").innerHTML = "";
      $("#playlistChips").innerHTML = "";
      $("#spotifyBox").innerHTML = '<div class="muted">Playlist picks appear with the selected path.</div>';
      return;
    }
    header.innerHTML =
      `Curated for <strong>${esc(goalLabel || "the selected path")}</strong> · ` +
      themes.map((t) => `<span class="badge theme">${esc(CONTENT.themeLabel(t))}</span>`).join(" ");

    const playlists = themes.flatMap((t) => CONTENT.THEMES[t].playlists);
    const idx = Math.min(state.playlistIdx, playlists.length - 1);
    const pl = playlists[idx];
    $("#playlistChips").innerHTML = playlists
      .map(
        (p, i) =>
          `<button class="btn small chip-btn ${i === idx ? "active" : ""}" data-playlist="${i}">${esc(p.title)}</button>`
      )
      .join("");
    $("#spotifyBox").innerHTML =
      `<iframe title="Spotify playlist ${esc(pl.title)}" loading="lazy"
        src="https://open.spotify.com/embed/playlist/${pl.id}"
        width="100%" height="232" style="border:0;border-radius:10px"
        allow="encrypted-media; fullscreen; autoplay"></iframe>
       <div class="row">
         <span class="muted">${esc(pl.note)}</span>
         <a class="muted" href="https://open.spotify.com/playlist/${pl.id}" target="_blank" rel="noopener">open in Spotify</a>
       </div>`;

    const take = (key, n) => {
      const out = [];
      for (const t of themes) {
        for (const item of CONTENT.THEMES[t][key]) {
          if (!out.some((x) => x.title === item.title)) out.push(item);
          if (out.length >= n) return out;
        }
      }
      return out;
    };

    $("#kitVideos").innerHTML = take("videos", 5)
      .map(
        (v) =>
          `<li><a href="${CONTENT.yt(v.q)}" target="_blank" rel="noopener">${esc(v.title)}</a></li>`
      )
      .join("");
    $("#kitMovies").innerHTML = take("movies", 4)
      .map(
        (m) =>
          `<li><a href="${CONTENT.yt(m.q)}" target="_blank" rel="noopener">${esc(m.title)}</a>
             <span class="muted">${esc(m.why)}</span></li>`
      )
      .join("");
    $("#kitArticles").innerHTML = take("articles", 6)
      .map((a) => `<li><a href="${a.url}" target="_blank" rel="noopener">${esc(a.title)}</a></li>`)
      .join("");
  }

  // ---------- shared bits ----------

  function showError(e) {
    const top = document.querySelector(".topbar");
    let box = document.getElementById("inlineError");
    if (!box) {
      box = document.createElement("div");
      box.id = "inlineError";
      box.className = "banner error";
      top.appendChild(box);
    }
    box.textContent = (e.code ? `[${e.code}] ` : "") + e.message;
    box.classList.remove("hidden");
  }

  function clearError() {
    const box = document.getElementById("inlineError");
    if (box) box.classList.add("hidden");
  }

  function scrollTo(sel) {
    document.querySelector(sel).scrollIntoView({ behavior: "smooth" });
  }

  function loadTheme() {
    const t = localStorage.getItem("beyond.ui.theme") || "light";
    document.documentElement.dataset.theme = t;
    $("#themeBtn").textContent = "Theme: " + t;
  }

  function toggleTheme() {
    const t = document.documentElement.dataset.theme === "dark" ? "light" : "dark";
    document.documentElement.dataset.theme = t;
    localStorage.setItem("beyond.ui.theme", t);
    $("#themeBtn").textContent = "Theme: " + t;
  }

  function renderHealthChip() {
    const h = state.health;
    const chip = $("#healthChip");
    if (!h) return;
    chip.className = "chip ok";
    chip.textContent = h.llm_enabled ? `model on: ${h.llm_model}` : "graph only (no model configured)";
  }
})();
