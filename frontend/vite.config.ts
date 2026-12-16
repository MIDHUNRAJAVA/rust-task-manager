import react from '@vitejs/plugin-react'
import { loadEnv } from 'vite'
import { defineConfig } from 'vitest/config'

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, '.', 'API_')
  return {
    plugins: [react()],
    server: {
      port: 5173,
      strictPort: true,
      // The browser calls /api/* on this origin and Vite forwards it, so the backend needs no CORS.
      proxy: {
        '/api': {
          target: env.API_PROXY_TARGET || 'http://127.0.0.1:8000',
          rewrite: (path) => path.replace(/^\/api/, ''),
        },
      },
    },
    test: { environment: 'jsdom', maxWorkers: 2 },
  }
})
