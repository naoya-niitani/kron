# Kron OS: Architecture & Vision (v4.1: Unified & Persistent)

Kron OS は、Google Workspace に最適化された、ブラウザ完結型の仮想 Linux 風 WebOS である。
OS のコアロジックを Rust (WebAssembly) に集約し、GAS の制約下で最高のパフォーマンスを発揮する **WASM-First** かつ **On-demand Loading** アーキテクチャを採用する。

## 1. デザイン・プリンシプル

1.  **Simple & Beautiful Naming**: 役割を端的に表す、ノイズのない命名（No Prefix）を徹底する。
2.  **Runtime Agnostic Kernel**: `kernel` は純粋な Rust で記述され、プラットフォーム固有の事情から完全に隔離される。
3.  **Lazy & Cached Loading**: 初期ロードを極小化し、機能（コマンド）は必要に応じて GAS からフェッチし、IndexedDB にキャッシュする。
4.  **Single Project Deployment**: すべての資産を単一の GAS プロジェクトに配置し、Google Workspace の認証・CORS の壁を回避する。

---

## 2. ディレクトリ構造 (Source Tree)

```bash
kron/
├── package.json                 # pnpm workspace 設定
├── Cargo.toml                   # Rust workspace 設定
├── pnpm-workspace.yaml
│
├── kernel/                      # 🧠 Core Domain (Pure Rust)
│   ├── sys/                     # 【Syscalls】 TS/外部との境界線 (FFI/Bindings)
│   ├── fs/                      # 【File System】 VFS, Inode, Mount, Path解決
│   ├── shell/                   # 【Interpreter】 Parser, Executor
│   ├── bin/                     # 【Executables】 コマンド（個別にWASM化）
│   └── driver/                  # 【Interfaces】 ストレージ抽象定義
│
├── web/                         # 🖥️ Client Layer
│   └── terminal/                # Web版ターミナル実装
│       ├── index.html
│       └── src/
│           ├── view/            # 描画ロジック (HTML/CSS)
│           ├── driver/          # WASMロード、GAS RPCブリッジ、キャッシュ管理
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

## 3. レイヤー別のランタイム戦略

### 3.1 Kernel (Rust / WASM)

- **Core Module**: VFS、Shell Parser、基本コマンドを含む最小限のバイナリ。初期ロード時に展開される。
- **Dynamic Modules**: `bin/` 配下の重いコマンド（`find`, `vim` 等）は個別に WASM 化。初回実行時にオンデマンドでフェッチされる。

### 3.2 Web (TypeScript) - WASM Host & Cache

- **Bootloader**: `core.wasm` をロードして OS を起動。
- **WASM Fetcher**: コマンド実行時、メモリ上または IndexedDB に WASM がなければ GAS RPC (`fetchWasm`) を叩いて取得する。
- **Persistence**: 取得した WASM バイナリは IndexedDB (`/var/cache/wasm`) に保存し、2 回目以降の通信を排除する。

---

## 4. VFS (仮想ファイルシステム) マウント定義

| 仮想パス      | 種別       | 保存先              | 役割                                             |
| :------------ | :--------- | :------------------ | :----------------------------------------------- |
| `/`           | **Memory** | WASM Heap           | 全ての起点の仮想空間。                           |
| `/bin`        | **ROM**    | WASM Binary         | ロード済みのコマンド。未ロード時は自動フェッチ。 |
| `/tmp`        | **RAM**    | SessionStorage      | 揮発性の一時領域。                               |
| `/var`        | **Local**  | IndexedDB           | **WASM キャッシュ**、端末固有設定。              |
| `/etc`        | **Cloud**  | `Drive/kron/etc/`   | ユーザーアカウント同期設定。                     |
| `/home`       | **Cloud**  | `Drive/kron/home/`  | ユーザー個人データ。                             |
| `/mnt/gdrive` | **Mount**  | `Google Drive Root` | 現実の Google Drive への透過アクセス。           |
