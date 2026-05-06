// 🌟 Rust の kernel/driver が呼び出してくる関数群

export function host_read_file(path: string): Uint8Array {
  // localStorage から取得してバイナリに変換
  const data = localStorage.getItem(`kron_fs_${path}`);
  if (data === null) {
    throw new Error('File not found');
  }
  return new TextEncoder().encode(data);
}

export function host_write_file(path: string, data: Uint8Array): void {
  // バイナリを文字列に変換して localStorage に保存
  const str = new TextDecoder().decode(data);
  localStorage.setItem(`kron_fs_${path}`, str);
  console.log(`[Host Adapter] Saved ${data.byteLength} bytes to ${path}`);
}

export function host_list_dir(_path: string): string[] {
  return []; // 今回はモックのため空配列
}

export function host_metadata(_path: string): string {
  return JSON.stringify({ file_type: 'File', size: 0 }); // モック
}
