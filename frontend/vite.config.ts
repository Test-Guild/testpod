import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
  plugins: [react(), tailwindcss()],
  server: {
    port: 5173,
    proxy: {
      '/api': { target: 'https://localhost:8443', secure: false, changeOrigin: true, ws: true },
      '/oauth': { target: 'https://localhost:8443', secure: false, changeOrigin: true },
      '/mock': { target: 'https://localhost:8443', secure: false, changeOrigin: true },
      '/graphql': { target: 'https://localhost:8443', secure: false, changeOrigin: true },
      '/.well-known': { target: 'https://localhost:8443', secure: false, changeOrigin: true },
      '/healthz': { target: 'https://localhost:8443', secure: false, changeOrigin: true },
      '/readyz': { target: 'https://localhost:8443', secure: false, changeOrigin: true },
      '/metrics': { target: 'https://localhost:8443', secure: false, changeOrigin: true }
    }
  }
});
