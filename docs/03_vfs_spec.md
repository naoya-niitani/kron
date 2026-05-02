# Kron OS: Virtual File System (VFS) Mount Specifications

本ドキュメントは、Kron OS カーネル（Rust/WASM）が管理する仮想ファイルシステム（VFS）のマウントポイントと物理バックエンドの対応を定義する。

## 1. マウントポイント定義矩陣 (Mount Point Matrix)

| 仮想パス      | レイヤー種別 | 物理バックエンド | 永続性          | 役割・用途                                      |
| :------------ | :----------- | :--------------- | :-------------- | :---------------------------------------------- |
| `/`           | **Memory**   | WASM Heap        | 揮発性          | VFS のルート。実行時パスルーター。              |
| `/bin`        | **ROM**      | WASM Binary      | リードオンリー  | システムコマンド。オンデマンドで取得・展開。    |
| `/tmp`        | **RAM**      | SessionStorage   | 揮発性          | プロセス間の一時ファイル。                      |
| `/var`        | **Local**    | IndexedDB        | 永続 (端末固有) | WASM キャッシュ等のローカルデータ。             |
| `/etc`        | **Cloud**    | Google Drive     | 永続 (同期)     | `Drive/kron/etc/` にバインド。システム設定。    |
| `/home`       | **Cloud**    | Google Drive     | 永続 (同期)     | `Drive/kron/home/` にバインド。ユーザーデータ。 |
| `/mnt/gdrive` | **Mount**    | Google Drive     | 永続            | `Drive/` ルートへの直結マウント。               |

---

## 2. I/O ルーティングフロー (例)

Kernel (WASM) の `vfs::Router` は、対象パスに応じて I/O の委譲先を決定する。

1. **`cat /var/log/syslog` の場合**:
   - `/var` プレフィックスを検知 -> IndexedDB ドライバーから即座に読み込む。
2. **`cat /home/user/notes.txt` の場合**:
   - `/home` プレフィックスを検知 -> 内部パスを `Drive/kron/home/user/notes.txt` に変換し、GAS RPC 経由で取得する。
