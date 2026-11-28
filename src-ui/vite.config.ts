import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'

// Use a port that does not collide with a Laravel/Vite app on 5173.
export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: {
    host: '127.0.0.1',
    port: 1420,
    strictPort: true,
  },
})
