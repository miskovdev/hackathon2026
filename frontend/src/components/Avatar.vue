<script setup>
import { computed } from 'vue'
import { avatarColor, initials } from '../lib/helpers'
const props = defineProps({ user: Object, lg: Boolean })
const bg = computed(() => avatarColor(props.user.id))
</script>
<template><span class="avatar" :class="{ lg }" :style="{ background: bg }" aria-hidden="true">{{ initials(user.name) }}</span></template>
