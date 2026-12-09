import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

// In dev the API runs on :8080 (cargo run); in production the Rust server serves dist/ itself.
export default defineConfig({
  plugins: [vue()],
  server: { port: 5173, proxy: { '/api': { target: process.env.API_URL || 'http://localhost:8080', changeOrigin: true } } },
  build: { outDir: 'dist', sourcemap: false }
})
