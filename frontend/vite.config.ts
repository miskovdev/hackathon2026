import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

// The Rust binary serves the built dist/ at "/" in release mode, so the app
// uses relative "/api/..." paths everywhere. In development, Vite proxies
// "/api" to the backend at http://localhost:8080.
export default defineConfig({
  base: "/",
  plugins: [vue()],
  server: {
    proxy: {
      "/api": {
        target: "http://localhost:8080",
        changeOrigin: true,
      },
    },
  },
  build: {
    outDir: "dist",
    sourcemap: false,
  },
});
