<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { api } from "../api";
import { useRequest } from "../composables/useRequest";
import type { GoalKind, PathChanges, PathMeta, PathStep, Role, SkillNode, User } from "../types";
import ErrorMessage from "../components/ErrorMessage.vue";
import GapPanel from "../components/GapPanel.vue";
import PathPanel from "../components/PathPanel.vue";
import AgentPanel from "../components/AgentPanel.vue";
import GoalMatcher from "../components/GoalMatcher.vue";

const props = defineProps<{ id: number }>();

const user = ref<User | null>(null);
const roles = ref<Role[]>([]);
const skills = ref<SkillNode[]>([]);
const path = ref<PathMeta | null>(null);
const steps = ref<PathStep[]>([]);
const changes = ref<PathChanges | null>(null);
const completedStepId = ref<number | null>(null);
const extras = ref<number[]>([]);

const { loading, error, run } = useRequest();

const goalKind = ref<GoalKind>("role");
const goalLabel = ref("");
const goalFreeText = ref("");
const newSkillId = ref(0);
const newSkillLevel = ref(2);
const newSkillYears = ref(0);
const extraId = ref(0);
const extraLevel = ref(3);

const kinds: GoalKind[] = ["role", "project", "stack"];

const activeStep = computed(() => steps.value.find((s) => s.status === "active") ?? null);
const sortedSkills = computed(() => [...skills.value].sort((a, b) => a.name.localeCompare(b.name)));
const extraSkills = computed(() => (user.value?.skills ?? []).filter((s) => extras.value.includes(s.skill_id)));

async function load() {
  await run(async () => {
    const [u, r, s] = await Promise.all([api.getUser(props.id), api.listRoles(), api.listSkills()]);
    user.value = u;
    roles.value = r;
    skills.value = s;
    goalKind.value = u.goal.kind;
    goalLabel.value = u.goal.label;
    goalFreeText.value = u.goal.free_text;
    const first = s[0]?.id ?? 0;
    if (newSkillId.value === 0) newSkillId.value = first;
    if (extraId.value === 0) extraId.value = first;
    path.value = null;
    steps.value = [];
    changes.value = null;
    completedStepId.value = null;
    return u;
  });
}

/** Goal, path and gap are all derived from the goal snapshot — invalidate them together. */
function goalChanged(updated: User) {
  user.value = updated;
  goalKind.value = updated.goal.kind;
  goalLabel.value = updated.goal.label;
  goalFreeText.value = updated.goal.free_text;
  path.value = null;
  steps.value = [];
  changes.value = null;
  completedStepId.value = null;
}

async function runGoal(promise: Promise<User>) {
  const updated = await run(() => promise);
  if (updated) goalChanged(updated);
}

function setRoleGoal(role: Role) {
  runGoal(api.setGoal(props.id, { kind: "role", label: role.name, free_text: "" }));
}

function saveGoal() {
  runGoal(
    api.setGoal(props.id, {
      kind: goalKind.value,
      label: goalLabel.value.trim(),
      free_text: goalFreeText.value.trim(),
    }),
  );
}

async function addSkill() {
  const updated = await run(() => api.setSkill(props.id, newSkillId.value, newSkillLevel.value, newSkillYears.value));
  if (updated) user.value = updated;
}

async function removeSkill(skillId: number) {
  const updated = await run(() => api.removeSkill(props.id, skillId));
  if (updated) user.value = updated;
}

async function addExtra() {
  const updated = await run(() => api.addExtra(props.id, extraId.value, extraLevel.value));
  if (updated) {
    user.value = updated;
    extras.value = [...extras.value, extraId.value];
  }
}

async function removeExtra(skillId: number) {
  const updated = await run(() => api.removeExtra(props.id, skillId));
  if (updated) {
    user.value = updated;
    extras.value = extras.value.filter((id) => id !== skillId);
  }
}

async function computePath() {
  const result = await run(() => api.buildPath(props.id));
  if (result) {
    path.value = result.path;
    steps.value = result.steps;
    // a recomputation reports what moved, so the path-change block is shown for
    // goal changes, extras and removals too, not only for a completed step
    const moved =
      result.changes.newly_active.length +
      result.changes.newly_blocked.length +
      result.changes.added_steps.length +
      result.changes.removed_steps.length +
      result.changes.invalidated_steps.length;
    changes.value = moved > 0 ? result.changes : null;
    completedStepId.value = null;
  }
}

async function completeStep(stepId: number) {
  const result = await run(async () => {
    const complete = await api.completeStep(props.id, stepId);
    // The progress check can change skill levels, so refetch the user.
    return { complete, refreshed: await api.getUser(props.id) };
  });
  if (result) {
    steps.value = result.complete.steps;
    changes.value = result.complete.changes;
    completedStepId.value = result.complete.completed_step_id;
    user.value = result.refreshed;
  }
}

onMounted(load);
watch(() => props.id, load);
</script>

<template>
  <p class="back"><RouterLink to="/">← all profiles</RouterLink></p>

  <ErrorMessage :message="error" />

  <section v-if="user" class="panel">
    <h2>{{ user.name }}</h2>
    <p class="meta">
      goal: <strong>{{ user.goal.label }}</strong>
      <span class="lvl">({{ user.goal.kind }})</span>
      <template v-if="user.goal.free_text"> · free text: “{{ user.goal.free_text }}”</template>
    </p>
    <p class="meta">{{ user.skills.length }} skills on record · user #{{ user.id }}</p>
  </section>

  <div class="cols">
    <div class="stack">
      <section class="panel">
        <header class="panel-head">
          <h2>Goal presets (roles)</h2>
        </header>
        <p v-if="!roles.length" class="empty">{{ loading ? "Loading roles…" : "No role presets available." }}</p>
        <ul class="plain">
          <li v-for="role in roles" :key="role.id" class="row">
            <div>
              <strong>{{ role.name }}</strong>
              <p class="reason">{{ role.description }}</p>
              <p class="detail">
                <span v-for="req in role.required_skills" :key="req.skill_id" class="chip">
                  {{ req.name }} · L{{ req.required_level }}
                </span>
              </p>
            </div>
            <button
              class="small"
              :disabled="loading || user?.goal.label === role.name"
              @click="setRoleGoal(role)"
            >Set as goal</button>
          </li>
        </ul>
      </section>

      <section class="panel">
        <header class="panel-head">
          <h2>Custom goal</h2>
          <button
            class="small"
            :disabled="loading || !goalLabel.trim()"
            @click="saveGoal"
          >Save goal</button>
        </header>
        <div class="form">
          <div class="form-row">
            <select v-model="goalKind">
              <option v-for="k in kinds" :key="k" :value="k">{{ k }}</option>
            </select>
            <input v-model="goalLabel" placeholder="Goal label" />
          </div>
          <input v-model="goalFreeText" placeholder="Free text (optional)" />
        </div>
      </section>

      <section class="panel">
        <header class="panel-head">
          <h2>Skills</h2>
        </header>
        <p v-if="!user?.skills.length" class="empty">No skills yet. Add one below.</p>
        <ul class="plain">
          <li v-for="skill in user?.skills ?? []" :key="skill.skill_id" class="row">
            <div>
              <strong>{{ skill.name }}</strong>
              <p class="lvl">level {{ skill.level }} / 5 · {{ skill.years_experience }} years experience</p>
            </div>
            <button class="small danger" :disabled="loading" @click="removeSkill(skill.skill_id)">Remove</button>
          </li>
        </ul>

        <h3>Add a skill</h3>
        <div class="form">
          <div class="form-row">
            <select v-model.number="newSkillId">
              <option v-for="skill in sortedSkills" :key="skill.id" :value="skill.id">{{ skill.name }}</option>
            </select>
            <input v-model.number="newSkillLevel" type="number" min="1" max="5" title="level 1-5" />
            <input v-model.number="newSkillYears" type="number" min="0" max="40" step="0.5" title="years of experience" />
            <button
              class="small"
              :disabled="loading || newSkillId === 0"
              @click="addSkill"
            >Add skill</button>
          </div>
        </div>
      </section>

      <section class="panel">
        <header class="panel-head">
          <h2>Extra skills on top of the goal</h2>
        </header>
        <p v-if="!extraSkills.length" class="empty">No extra skills added in this session.</p>
        <ul class="plain">
          <li v-for="skill in extraSkills" :key="skill.skill_id" class="row">
            <div>
              <strong>{{ skill.name }}</strong>
              <p class="lvl">level {{ skill.level }}</p>
            </div>
            <button class="small danger" :disabled="loading" @click="removeExtra(skill.skill_id)">Remove extra</button>
          </li>
        </ul>

        <h3>Add an extra skill</h3>
        <div class="form">
          <div class="form-row">
            <select v-model.number="extraId">
              <option v-for="skill in sortedSkills" :key="skill.id" :value="skill.id">{{ skill.name }}</option>
            </select>
            <input v-model.number="extraLevel" type="number" min="1" max="5" title="level 1-5" />
            <button
              class="small"
              :disabled="loading || extraId === 0"
              @click="addExtra"
            >Add extra</button>
          </div>
        </div>
      </section>
    </div>

    <div class="stack">
      <GapPanel
        :key="`gap-${user?.goal.kind}-${user?.goal.label}`"
        :user-id="props.id"
        :skills="skills"
      />

      <PathPanel
        :path="path"
        :steps="steps"
        :changes="changes"
        :completed-step-id="completedStepId"
        :loading="loading"
        @recompute="computePath"
        @complete="completeStep"
      />

      <AgentPanel
        :key="`agent-${activeStep?.id ?? 0}`"
        :user-id="props.id"
        :step="activeStep"
      />

      <GoalMatcher
        :user-id="props.id"
        @updated="goalChanged"
      />
    </div>
  </div>
</template>
