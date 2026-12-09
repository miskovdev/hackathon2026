<script setup lang="ts">
import type { Source } from "../types";

defineProps<{ source: Source; degraded: boolean; note?: string }>();
</script>

<template>
  <div v-if="degraded" class="banner-warn" role="alert">
    <strong>The model call failed — this result is the deterministic graph fallback (source: “{{ source }}”), not an LLM answer.</strong>
    <p v-if="note">Note from the backend: {{ note }}</p>
  </div>
</template>
