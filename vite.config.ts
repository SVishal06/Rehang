import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

export default defineConfig({
  root: 'src/renderer',
  plugins: [react()],
  build: { outDir: '../../out', emptyOutDir: true, target: 'chrome120' },
  server: { port: 5199, strictPort: true }
})
