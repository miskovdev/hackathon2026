<script setup>
import { useApp } from '../stores/app'
import Icon from './Icon.vue'
const app = useApp()
</script>
<template>
  <div class="toasts" aria-live="polite"><div v-for="t in app.toasts" :key="t.id" class="toast"><Icon :name="t.icon" /><span>{{ t.msg }}</span></div></div>
</template>
