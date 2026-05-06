import { IStorageAdapter } from '../../ports/storage';

export class LocalWebDavAdapter implements IStorageAdapter {
  private url: string;
  private authHeader: string;

  constructor(url: string, user: string, pass: string) {
    this.url = url;
    this.authHeader = `Basic ${Buffer.from(`${user}:${pass}`).toString('base64')}`;
  }

  async healthCheck(): Promise<boolean> {
    try {
      const res = await fetch(this.url, {
        headers: { Authorization: this.authHeader },
      });
      return res.ok;
    } catch (e) {
      console.error('[WebDAV Error]', e);
      return false;
    }
  }
}
