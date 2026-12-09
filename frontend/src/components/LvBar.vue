<script setup>
defineProps({ have: Number, need: Number })
</script>
<template>
  <div class="lvbar" role="img" :aria-label="`Current level ${have}, target ${need}`"><i :style="{ width: have * 20 + '%' }"></i><b :style="{ left: need * 20 + '%' }"></b></div>
</template>
