<script setup lang="ts">
import { RouterView } from "vue-router";
</script>

<template>
  <header class="topbar">
    <RouterLink to="/" class="brand">Learning Path</RouterLink>
    <span class="tagline">skills graph · gap analysis · adaptive path · LLM agent</span>
  </header>

  <main class="page">
    <RouterView />
  </main>
</template>
