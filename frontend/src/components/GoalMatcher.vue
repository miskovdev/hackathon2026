<script setup lang="ts">
import { ref } from "vue";
import { api } from "../api";
import { useRequest } from "../composables/useRequest";
import type { AgentGoal, User } from "../types";
import DegradedBanner from "./DegradedBanner.vue";
import ErrorMessage from "./ErrorMessage.vue";

const props = defineProps<{ userId: number }>();
const emit = defineEmits<{ (event: "updated", user: User): void }>();

const { loading, error, run } = useRequest();
const text = ref("");
const result = ref<AgentGoal | null>(null);
const applied = ref(false);

async function match() {
  const answer = await run(() => api.matchGoal(text.value.trim()));
  if (answer) {
    result.value = answer;
    applied.value = false;
  }
}

async function applyGoal() {
  if (!result.value) return;
  const goal = result.value;
  const user = await run(() =>
    api.setGoal(props.userId, { kind: "role", label: goal.label, free_text: text.value.trim() }),
  );
  if (user) {
    emit("updated", user);
    applied.value = true;
  }
}
</script>

<template>
  <section class="panel">
    <header class="panel-head">
      <h2>Agent goal matcher</h2>
      <button class="small" :disabled="loading || !text.trim()" @click="match">
        {{ loading ? "Matching…" : "Match a goal" }}
      </button>
    </header>

    <div class="form">
      <textarea
        v-model="text"
        rows="3"
        placeholder="Free text, e.g. “I want to become a data engineer”"
      ></textarea>
    </div>

    <ErrorMessage :message="error" />

    <template v-if="result">
      <DegradedBanner :source="result.source" :degraded="result.degraded" />

      <p class="meta">
        Suggested goal: <strong>{{ result.label }}</strong>
        <button
          class="small ghost"
          style="margin-left: 8px"
          :disabled="loading || applied"
          @click="applyGoal"
        >{{ applied ? "Goal applied" : "Apply as goal" }}</button>
      </p>

      <ul class="plain">
        <li v-for="skill in result.skills" :key="skill.skill_id" class="row">
          <div>
            <strong>{{ skill.name }}</strong>
            <p class="confidence">{{ Math.round(skill.confidence * 100) }}% confidence</p>
            <div class="bar"><span :style="{ width: `${Math.round(skill.confidence * 100)}%` }"></span></div>
          </div>
          <span class="lvl">skill #{{ skill.skill_id }}</span>
        </li>
      </ul>
      <p v-if="!result.skills.length" class="empty">No skills matched.</p>
    </template>
  </section>
</template>
