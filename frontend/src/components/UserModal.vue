<script setup>
import { reactive } from 'vue'
import { api } from '../api'
import { useApp } from '../stores/app'
import { first } from '../lib/helpers'
const props = defineProps({ person: Object })
const emit = defineEmits(['close'])
const app = useApp()
const f = reactive({ name: props.person ? props.person.name : '', roleId: props.person ? props.person.roleId || '' : '', years: props.person ? props.person.years : 2, seed: true })
async function save() {
  try {
    if (props.person) {
      const r = await api.put('/users/' + props.person.id, { name: f.name, roleId: f.roleId, years: +f.years || 0 })
      if (app.user.id === props.person.id) app.user = r.user
      app.toast('Saved')
    } else {
      const r = await api.post('/users', { name: f.name, roleId: f.roleId || null, years: +f.years || 0, seedSkills: f.seed })
      app.toast(r.user.name + ' added — set a goal for them')
    }
    await app.refreshUsers(); emit('close', true)
  } catch (e) { app.fail(e) }
}
</script>

<template>
  <div class="modal-bg" @click.self="emit('close')" @keydown.esc="emit('close')">
    <form class="modal" role="dialog" aria-modal="true" :aria-label="person ? 'Edit person' : 'Add person'" @submit.prevent="save">
      <h2>{{ person ? 'Edit person' : 'Add person' }}</h2>
      <label class="field">Name<input v-model="f.name" type="text" required maxlength="80" autofocus></label>
      <label class="field">Current role<select v-model="f.roleId"><option value="">— not set —</option><option v-for="r in app.roles" :key="r.id" :value="r.id">{{ r.title }}</option></select></label>
      <label class="field">Years of experience<input v-model="f.years" type="number" min="0" max="50"></label>
      <label v-if="!person" class="row"><input v-model="f.seed" type="checkbox"><span>Start with the typical skills for that role</span></label>
      <div class="row" style="justify-content:flex-end"><button type="button" class="btn" @click="emit('close')">Cancel</button><button class="btn primary" type="submit">{{ person ? 'Save' : 'Add person' }}</button></div>
    </form>
  </div>
</template>
