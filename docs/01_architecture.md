# Kron OS: Architecture

Kron OS は、特定のクラウドに依存しない、ブラウザ完結型のユニバーサル仮想 WebOS である。
「Ports and Adapters（ヘキサゴナルアーキテクチャ）」を採用し、コアロジックを外部環境（ストレージ、ネットワーク）から完全に隔離する。

## 1. デザイン・プリンシプル (v5.0)

1.  **Storage Agnostic Kernel**: Kernel は抽象化された `FileSystem Port` とのみ通信し、実際の物理ストレージ（Drive, S3, Local）の詳細を知らない。
2.  **Adapter Interface**: Web (TypeScript) 層が Adapter となり、環境に応じて動的に I/O 実装を注入する。
3.  **WASM-First Computation**: 複雑な計算・パース・暗号化はすべて Kernel (Rust) で行い、Adapter は単純なデータ転送に徹する。
4.  **Future-Ready Cloud**: 長期的には Cloud レイヤー（現在の GAS）も Rust (WebAssembly / Edge) へ移行可能な境界設計を行う。

---

## 2. ディレクトリ構造 (Source Tree)

```bash
kron/
├── package.json                 # pnpm workspace 設定
├── Cargo.toml                   # Rust workspace 設定
├── pnpm-workspace.yaml
│
├── kernel/                      # 🧠 Core Domain (Pure Rust / WASM)
│   ├── sys/                     # 【Syscalls】 TS/外部との境界線 (FFI/Bindings)
│   ├── fs/                      # 【File System】 VFS, Inode, Mount, Path解決
│   ├── shell/                   # 【Interpreter】 Parser, Executor
│   ├── bin/                     # 【Executables】 コマンド（個別にWASM化）
│   └── driver/                  # 【Interfaces】 ストレージ抽象定義 (Ports)
│
├── web/                         # 🖥️ Client Layer (TypeScript)
│   └── terminal/                # Web版ターミナル実装
│       ├── index.html
│       └── src/
│           ├── view/            # 描画ロジック (HTML/CSS)
│           ├── adapter/         # 各種ストレージや環境への接続実装
│           ├── driver/          # WASMロード、キャッシュ管理
│           └── core/            # UI状態管理
│
├── cloud/                       # ☁️ Infrastructure Layer
│   └── gas/                     # Google Apps Script 実装
│       ├── appsscript.json
│       └── src/
│           ├── rpc/             # 公開API（WASMフェッチ, Drive操作）
│           └── fs/              # Google Drive API 物理操作
│
├── packages/                    # 📦 Shared Assets
│   └── types/                   # TS/Rust 共通型定義
│
└── tools/                       # 🛠️ Development Tools
    └── build/                   # WASMコンパイル、インライン化、デプロイ
```

---

## 3. Ports and Adapters アーキテクチャ

### 3.1 Kernel Port (Rust)

Kernel は、ファイル操作に必要な機能をインターフェース（Trait）として定義する。

- `read(path)`, `write(path, data)`, `list(path)`, `metadata(path)`

### 3.2 Host Adapters (TypeScript)

Web 実行環境において、以下の Adapter をマウントポイントごとに使い分ける。

- **Google Drive Adapter**: GAS RPC 経由でのマウント。
- **S3/Cloud Adapter**: 各種クラウド SDK 経由での直接マウント。
- **Local FS Adapter**: Browser File System Access API によるローカルフォルダマウント。
- **Mock / Memory Adapter**: 開発用のモックストレージや、高速な一時領域（`/tmp`）。

---

## 4. レイヤー別のランタイム戦略

### 4.1 Kernel (Rust / WASM)

- **Core Module**: VFS、Shell Parser、基本コマンドを含む最小限のバイナリ。初期ロード時に展開される。
- **Dynamic Modules**: `bin/` 配下の重いコマンド（`find`, `vim` 等）は個別に WASM 化。初回実行時にオンデマンドでフェッチされる。

### 4.2 Web (TypeScript) - WASM Host & Cache

- **Bootloader**: `core.wasm` をロードして OS を起動。
- **WASM Fetcher**: コマンド実行時、メモリ上または IndexedDB に WASM がなければ Adapter 経由で取得する。
- **Persistence**: 取得した WASM バイナリは IndexedDB (`/var/cache/wasm`) に保存し、2 回目以降の通信を排除する。

---

## 5. VFS (仮想ファイルシステム) マウント定義

| 仮想パス | 種別       | 保存先             | 役割                                                         |
| :------- | :--------- | :----------------- | :----------------------------------------------------------- |
| `/`      | **Memory** | WASM Heap          | 全ての起点の仮想空間。                                       |
| `/bin`   | **ROM**    | WASM Binary        | ロード済みのコマンド。未ロード時は自動フェッチ。             |
| `/tmp`   | **RAM**    | SessionStorage     | 揮発性の一時領域。                                           |
| `/var`   | **Local**  | IndexedDB          | **WASM キャッシュ**、端末固有設定。                          |
| `/etc`   | **Cloud**  | `Drive/kron/etc/`  | ユーザーアカウント同期設定。                                 |
| `/home`  | **Cloud**  | `Drive/kron/home/` | ユーザー個人データ。                                         |
| `/mnt/*` | **Mount**  | `Any Adapter`      | 任意のストレージ（G Drive, S3, Local）へのマウントポイント。 |
