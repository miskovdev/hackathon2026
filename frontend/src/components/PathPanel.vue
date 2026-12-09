<script setup lang="ts">
import type { PathChanges, PathMeta, PathStep } from "../types";

const props = defineProps<{
  path: PathMeta | null;
  steps: PathStep[];
  changes: PathChanges | null;
  completedStepId: number | null;
  loading: boolean;
}>();

const emit = defineEmits<{
  (event: "recompute"): void;
  (event: "complete", stepId: number): void;
}>();

function stepLabel(stepId: number): string {
  const step = props.steps.find((s) => s.id === stepId);
  return step ? `${step.name} (#${step.id})` : `#${stepId}`;
}

function blockedByName(id: number): string {
  const step = props.steps.find((s) => s.skill_id === id);
  return step ? step.name : `skill #${id}`;
}
</script>

<template>
  <section class="panel">
    <header class="panel-head">
      <h2>Learning path</h2>
      <button class="small" :disabled="loading" @click="emit('recompute')">
        {{ loading ? "Computing…" : "Compute path" }}
      </button>
    </header>

    <p v-if="path" class="meta">
      Path #{{ path.id }} · goal snapshot: <strong>{{ path.goal_snapshot }}</strong>
    </p>

    <p v-if="!steps.length && !loading" class="empty">No path yet. Run it after the gap analysis.</p>

    <ol class="timeline">
      <li v-for="step in steps" :key="step.id" :class="`status-${step.status}`">
        <span class="pos">{{ step.position }}</span>
        <div class="step-body">
          <div class="step-title">
            <strong>{{ step.name }}</strong>
            <span class="badge" :class="`badge-${step.status}`">{{ step.status }}</span>
            <span class="target">target level {{ step.target_level }}</span>
            <button
              v-if="step.status === 'active'"
              class="small"
              :disabled="loading"
              @click="emit('complete', step.id)"
            >Complete step</button>
          </div>
          <p class="reason">{{ step.reason }}</p>
          <p v-if="step.blocked_by.length" class="blocked">
            blocked by:
            <span v-for="id in step.blocked_by" :key="id" class="chip">{{ blockedByName(id) }}</span>
          </p>
        </div>
      </li>
    </ol>

    <section v-if="changes" class="changes">
      <h3>
        <template v-if="completedStepId !== null">
          Path recomputed after completing step #{{ completedStepId }}
        </template>
        <template v-else>
          Path recomputed — {{ changes.newly_active.length + changes.newly_blocked.length + changes.added_steps.length + changes.removed_steps.length + changes.invalidated_steps.length }} step(s) moved
        </template>
      </h3>
      <div class="change-grid">
        <div class="gap-group">
          <h3>Newly active</h3>
          <p v-if="!changes.newly_active.length" class="none">none</p>
          <span v-for="id in changes.newly_active" :key="id" class="chip chip-active">{{ stepLabel(id) }}</span>
        </div>
        <div class="gap-group">
          <h3>Newly blocked</h3>
          <p v-if="!changes.newly_blocked.length" class="none">none</p>
          <span v-for="id in changes.newly_blocked" :key="id" class="chip chip-blocked">{{ stepLabel(id) }}</span>
        </div>
        <div class="gap-group">
          <h3>Added steps</h3>
          <p v-if="!changes.added_steps.length" class="none">none</p>
          <span v-for="id in changes.added_steps" :key="id" class="chip chip-added">{{ stepLabel(id) }}</span>
        </div>
        <div class="gap-group">
          <h3>Removed steps</h3>
          <p v-if="!changes.removed_steps.length" class="none">none</p>
          <span v-for="id in changes.removed_steps" :key="id" class="chip chip-removed">{{ stepLabel(id) }}</span>
        </div>
        <div class="gap-group">
          <h3>Invalidated steps</h3>
          <p v-if="!changes.invalidated_steps.length" class="none">none</p>
          <span v-for="id in changes.invalidated_steps" :key="id" class="chip chip-invalid">{{ stepLabel(id) }}</span>
        </div>
      </div>
    </section>
  </section>
</template>
