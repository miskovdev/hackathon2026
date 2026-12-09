<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useRouter } from "vue-router";
import { api } from "../api";
import { useRequest } from "../composables/useRequest";
import type { GoalKind, User } from "../types";
import ErrorMessage from "../components/ErrorMessage.vue";

const router = useRouter();
const { loading, error, run } = useRequest();
const users = ref<User[]>([]);

const name = ref("");
const kind = ref<GoalKind>("role");
const label = ref("");
const freeText = ref("");

const kinds: GoalKind[] = ["role", "project", "stack"];

async function load() {
  const list = await run(() => api.listUsers());
  if (list) users.value = list;
}

async function create() {
  const created = await run(() =>
    api.createUser(name.value.trim(), {
      kind: kind.value,
      label: label.value.trim(),
      free_text: freeText.value.trim(),
    }),
  );
  if (created) {
    users.value = [created, ...users.value];
    name.value = "";
    label.value = "";
    freeText.value = "";
    router.push(`/users/${created.id}`);
  }
}

onMounted(load);
</script>

<template>
  <div class="cols">
    <section class="panel">
      <header class="panel-head">
        <h2>Profiles</h2>
        <button class="small ghost" :disabled="loading" @click="load">
          {{ loading ? "Loading…" : "Refresh" }}
        </button>
      </header>

      <ErrorMessage :message="error" />

      <p v-if="!users.length && !loading" class="empty">No users yet — create the first one.</p>

      <ul class="plain">
        <li v-for="user in users" :key="user.id" class="row user-row">
          <div>
            <strong>{{ user.name }}</strong>
            <p class="goal">
              goal: {{ user.goal.label }}
              <span class="lvl">({{ user.goal.kind }})</span>
              · {{ user.skills.length }} skills
            </p>
          </div>
          <button class="small" @click="router.push(`/users/${user.id}`)">Open</button>
        </li>
      </ul>
    </section>

    <section class="panel">
      <header class="panel-head">
        <h2>Create a profile</h2>
      </header>

      <div class="form">
        <input v-model="name" placeholder="Name, e.g. Ada" />
        <div class="form-row">
          <select v-model="kind">
            <option v-for="k in kinds" :key="k" :value="k">{{ k }}</option>
          </select>
          <input v-model="label" placeholder="Goal label, e.g. Senior Backend Engineer" />
        </div>
        <input v-model="freeText" placeholder="Free text (optional)" />
        <div class="form-row">
          <button
            :disabled="loading || !name.trim() || !label.trim()"
            @click="create"
          >{{ loading ? "Creating…" : "Create user" }}</button>
        </div>
      </div>

      <ErrorMessage :message="error" />
    </section>
  </div>
</template>
