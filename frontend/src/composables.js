import { ref, watch, onUnmounted } from 'vue'
import { useApp } from './stores/app'

/** Loads data for the current person and reloads whenever that person's data changes (any mutation replaces app.user). */
export function useUserData(fetcher) {
  const app = useApp()
  const data = ref(null)
  const loading = ref(true)
  const error = ref(null)
  let seq = 0
  async function load() {
    if (!app.user) return
    const my = ++seq
    try {
      const r = await fetcher(app.user.id)
      if (my === seq) { data.value = r; error.value = null }
    } catch (e) {
      if (my === seq) error.value = e.message
    } finally {
      if (my === seq) loading.value = false
    }
  }
  const stop = watch(() => app.user, load, { immediate: true })
  onUnmounted(() => { stop(); seq++ })
  return { data, loading, error, reload: load }
}
