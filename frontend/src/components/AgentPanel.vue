<script setup lang="ts">
import { ref } from "vue";
import { api } from "../api";
import { useRequest } from "../composables/useRequest";
import type { AgentExplain, PathStep } from "../types";
import DegradedBanner from "./DegradedBanner.vue";
import ErrorMessage from "./ErrorMessage.vue";

const props = defineProps<{ userId: number; step: PathStep | null }>();

const { loading, error, run } = useRequest();
const result = ref<AgentExplain | null>(null);

async function ask() {
  if (!props.step) return;
  const step = props.step;
  const answer = await run(() => api.explain(props.userId, step.skill_id, step.id));
  if (answer) result.value = answer;
}
</script>

<template>
  <section class="panel">
    <header class="panel-head">
      <h2>Agent</h2>
      <button class="small" :disabled="loading || !props.step" @click="ask">
        {{ loading ? "Asking…" : "Ask the agent" }}
      </button>
    </header>

    <p v-if="props.step" class="meta">
      Active step #{{ props.step.id }} · <strong>{{ props.step.name }}</strong>
      (target level {{ props.step.target_level }})
    </p>
    <p v-else class="empty">There is no active step. Compute the path and complete its steps to unlock the agent.</p>

    <ErrorMessage :message="error" />

    <template v-if="result">
      <DegradedBanner :source="result.source" :degraded="result.degraded" :note="result.note" />

      <h3>Summary</h3>
      <p>{{ result.summary }}</p>

      <h3>Focus</h3>
      <p v-if="!result.focus.length" class="empty">No focus points.</p>
      <span v-for="item in result.focus" :key="item" class="chip">{{ item }}</span>

      <h3>Resources</h3>
      <p v-if="!result.resources.length" class="empty">No resources.</p>
      <ul class="plain resources">
        <li v-for="res in result.resources" :key="res.title + res.url">
          <a :href="res.url" target="_blank" rel="noopener">{{ res.title }}</a>
          <span class="lvl"> · {{ res.kind }}</span>
        </li>
      </ul>

      <h3>Exercise</h3>
      <p>{{ result.exercise }}</p>
    </template>
  </section>
</template>
