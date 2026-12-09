<script setup>
import { computed } from 'vue'
import { md } from '../lib/helpers'
const props = defineProps({ text: String })
const html = computed(() => md(props.text))
</script>
<template><span v-html="html" /></template>
