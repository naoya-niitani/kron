import { IStorageAdapter } from '../ports/storage';

export class CloudController {
  // コンストラクタでストレージの実装（WebDAV または Drive）を受け取る
  constructor(private storage: IStorageAdapter) {}

  async handleHealthCheck() {
    const isOk = await this.storage.healthCheck();
    if (isOk) {
      return { status: 'ok', message: 'Connected to Storage via Cloud Controller!' };
    } else {
      return { status: 'error', message: 'Cloud Storage Error' };
    }
  }
}
