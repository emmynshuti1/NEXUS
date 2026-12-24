import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'
import theme from './scripts/theme-plugin.mjs'

export default defineConfig({
  plugins: [theme(), react()],
  clearScreen: false,
  server: { port: 5317, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
  build: { target: 'edge120', chunkSizeWarningLimit: 1200 },
})
