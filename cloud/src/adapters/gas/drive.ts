import { IStorageAdapter } from '../../ports/storage';

export class GasDriveAdapter implements IStorageAdapter {
  async healthCheck(): Promise<boolean> {
    try {
      // 本来はここで DriveApp.getRootFolder() など GAS 固有の API を叩きます
      // 今回はモックとして true を返します
      return true;
    } catch (e) {
      console.error('Health check failed:', e);
      return false;
    }
  }
}
