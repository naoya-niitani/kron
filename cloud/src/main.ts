import { serve } from '@hono/node-server';
import { Hono } from 'hono';
import { cors } from 'hono/cors';

import { LocalWebDavAdapter } from './adapters/local/webdav';
import { CloudController } from './core/controller';

const app = new Hono();
app.use('*', cors());

// WebDAV アダプターの初期化 (環境変数から取得)
const webdavUrl = `http://webdav:${process.env.WEBDAV_PORT || 8080}/`;
const storageAdapter = new LocalWebDavAdapter(
  webdavUrl,
  process.env.WEBDAV_USER || 'kron',
  process.env.WEBDAV_PASS || 'kron',
);

// コントローラーにアダプターを注入 (DI)
const controller = new CloudController(storageAdapter);

// ルーティング
app.get('/api/health', async (context) => {
  const result = await controller.handleHealthCheck();
  return context.json(result, result.status === 'ok' ? 200 : 500);
});

const port = parseInt(process.env.CLOUD_PORT || '4000', 10);
console.log(`\n☁️  Local Cloud Emulator (Hono) is running on http://localhost:${port}\n`);

serve({ fetch: app.fetch, port });
