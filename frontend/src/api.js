// Thin fetch wrapper around the Rust API. Errors carry the server's message.
async function req(method, path, body) {
  let res
  try {
    res = await fetch('/api' + path, { method, headers: body ? { 'Content-Type': 'application/json' } : undefined, body: body ? JSON.stringify(body) : undefined })
  } catch (e) {
    throw new Error('Cannot reach the API — is the backend running?')
  }
  const data = await res.json().catch(() => null)
  if (!res.ok) throw new Error((data && data.error) || `Request failed (HTTP ${res.status})`)
  return data
}
export const api = {
  get: (p) => req('GET', p),
  post: (p, b) => req('POST', p, b || {}),
  put: (p, b) => req('PUT', p, b || {}),
  del: (p) => req('DELETE', p)
}
