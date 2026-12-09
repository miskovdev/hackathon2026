<script setup lang="ts">
import { computed, ref } from "vue";
import { api } from "../api";
import { useRequest } from "../composables/useRequest";
import type { Gap, SkillNode } from "../types";
import ErrorMessage from "./ErrorMessage.vue";

const props = defineProps<{ userId: number; skills: SkillNode[] }>();

const { loading, error, run } = useRequest();
const gap = ref<Gap | null>(null);

const names = computed(() => new Map(props.skills.map((s) => [s.id, s.name])));

function skillName(id: number): string {
  return names.value.get(id) ?? `skill #${id}`;
}

async function analyze() {
  const result = await run(() => api.analyzeGap(props.userId));
  if (result) gap.value = result;
}
</script>

<template>
  <section class="panel">
    <header class="panel-head">
      <h2>Gap analysis</h2>
      <button class="small" :disabled="loading" @click="analyze">
        {{ loading ? "Analyzing…" : "Run gap analysis" }}
      </button>
    </header>

    <p v-if="gap" class="meta">Goal: <strong>{{ gap.goal }}</strong></p>

    <ErrorMessage :message="error" />

    <p v-if="!gap && !loading" class="empty">Compare the user's skills against the goal requirements.</p>

    <template v-if="gap">
      <section class="gap-group gap-missing">
        <h3>Missing ({{ gap.missing.length }})</h3>
        <p v-if="!gap.missing.length" class="empty">Nothing missing.</p>
        <ul class="plain">
          <li v-for="item in gap.missing" :key="item.skill_id" class="row">
            <div>
              <strong>{{ item.name }}</strong>
              <p class="level-compare">
                required <span class="to">{{ item.required_level }}</span> ·
                current <span class="from">{{ item.current_level }}</span>
              </p>
              <p v-if="item.reason" class="reason">{{ item.reason }}</p>
              <p v-if="item.prerequisite_of != null" class="reason">
                prerequisite of {{ skillName(item.prerequisite_of) }}
              </p>
            </div>
            <span class="badge badge-pending">missing</span>
          </li>
        </ul>
      </section>

      <section class="gap-group gap-insufficient">
        <h3>Insufficient ({{ gap.insufficient.length }})</h3>
        <p v-if="!gap.insufficient.length" class="empty">All owned skills meet their targets.</p>
        <ul class="plain">
          <li v-for="item in gap.insufficient" :key="item.skill_id" class="row">
            <div>
              <strong>{{ item.name }}</strong>
              <p class="level-compare">
                required <span class="to">{{ item.required_level }}</span> ·
                current <span class="from">{{ item.current_level }}</span>
              </p>
            </div>
            <span class="badge badge-active">level up</span>
          </li>
        </ul>
      </section>

      <section class="gap-group gap-covered">
        <h3>Covered ({{ gap.covered.length }})</h3>
        <p v-if="!gap.covered.length" class="empty">Nothing covered yet.</p>
        <ul class="plain">
          <li v-for="item in gap.covered" :key="item.skill_id" class="row">
            <div>
              <strong>{{ item.name }}</strong>
              <p class="level-compare">current <span class="to">{{ item.current_level }}</span></p>
            </div>
            <span class="badge badge-done">covered</span>
          </li>
        </ul>
      </section>
    </template>
  </section>
</template>
