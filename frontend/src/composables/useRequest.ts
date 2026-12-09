import { ref, type Ref } from "vue";
import { formatError } from "../api";

export interface UseRequest {
  loading: Ref<boolean>;
  error: Ref<string | null>;
  /** Runs one request, tracking pending state and decoding failures into a display string. */
  run: <T>(fn: () => Promise<T>) => Promise<T | null>;
}

export function useRequest(): UseRequest {
  const loading = ref(false);
  const error = ref<string | null>(null);

  async function run<T>(fn: () => Promise<T>): Promise<T | null> {
    loading.value = true;
    error.value = null;
    try {
      return await fn();
    } catch (e) {
      error.value = formatError(e);
      return null;
    } finally {
      loading.value = false;
    }
  }

  return { loading, error, run };
}
