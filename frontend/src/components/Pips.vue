<script setup>
defineProps({ level: Number })
</script>
<template><span class="pips" role="img" :aria-label="`Level ${level} of 5`"><span v-for="i in 5" :key="i" :class="{ on: i <= level }"></span></span></template>
