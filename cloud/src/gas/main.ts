/// <reference types="google-apps-script" />

import { GasDriveAdapter } from '../adapters/gas/drive';
import { CloudController } from '../core/controller';

// 🌟 GAS がエントリーポイントとして認識しやすいように、明確な関数として定義
function doGet(_e: any) {
  const storageAdapter = new GasDriveAdapter();
  const controller = new CloudController(storageAdapter);

  void controller.handleHealthCheck();

  return ContentService.createTextOutput(
    JSON.stringify({ status: 'ok', message: 'GAS Endpoint ready' }),
  ).setMimeType(ContentService.MimeType.JSON);
}

// GAS (V8) ランタイムのグローバルスコープに関数を露出させる
(globalThis as any).doGet = doGet;
