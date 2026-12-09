<script setup>
import { ICONS } from '../lib/icons'
defineProps({ name: String })
</script>
<template>
  <svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" v-html="ICONS[name] || ''" />
</template>
