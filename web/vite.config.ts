import { defineConfig, loadEnv } from 'vite';

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd() + '/../', '');

  return {
    root: '.',
    server: {
      host: '0.0.0.0',
      port: parseInt(env.VITE_PORT) || 3000,
      watch: { usePolling: true },
      proxy: {
        '/api': {
          target: `http://localhost:${env.CLOUD_PORT || 4000}`,
          changeOrigin: true,
        },
      },
    },
  };
});
