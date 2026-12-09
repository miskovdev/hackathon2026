<script setup>
import { api } from '../api'
import { useApp } from '../stores/app'
const props = defineProps({ person: Object })
const emit = defineEmits(['close'])
const app = useApp()
async function go() {
  try {
    await api.del('/users/' + props.person.id)
    await app.refreshUsers()
    if (app.user.id === props.person.id) await app.selectUser(app.users[0].id)
    app.toast('Person removed'); emit('close', true)
  } catch (e) { app.fail(e) }
}
</script>

<template>
  <div class="modal-bg" @click.self="emit('close')">
    <div class="modal" role="alertdialog" aria-modal="true"><h2>Delete {{ person.name }}?</h2>
      <p class="muted">Their skills, goal and progress will be removed from the database.</p>
      <div class="row" style="justify-content:flex-end"><button class="btn" @click="emit('close')">Cancel</button><button class="btn accent" @click="go">Delete</button></div></div>
  </div>
</template>
