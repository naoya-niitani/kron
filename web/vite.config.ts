import path from 'path';
import { defineConfig, loadEnv } from 'vite';

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd() + '/../', '');

  return {
    root: '.',
    resolve: {
      // WASM が "./adapter.js" を要求した際に、TypeScript ファイルへ誘導する
      alias: {
        './adapter.js': path.resolve(__dirname, './src/adapter.ts'),
      },
    },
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
