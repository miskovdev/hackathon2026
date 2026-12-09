<script setup>
import { useApp } from '../stores/app'
import { first } from '../lib/helpers'
import Icon from './Icon.vue'
defineProps({ title: String })
const app = useApp()
</script>
<template>
  <div class="card"><div class="empty"><Icon name="target" /><h3>No goal yet for {{ first(app.user.name) }}</h3><p>{{ title }}</p>
    <router-link class="btn primary" to="/goal">Set a goal <Icon name="right" /></router-link></div></div>
</template>
