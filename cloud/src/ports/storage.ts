export interface IStorageAdapter {
  healthCheck(): Promise<boolean>;
  // 将来的にはここに readFile(path), writeFile(path, data) などを追加します
}
