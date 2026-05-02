# Kron OS: Environment & Runtime Guide

本書では、Kron OS を開発・実行する上での環境要件、ビルドパイプライン、および各ランタイム（実行環境）における制約と、それを回避するためのアーキテクチャ上の考慮事項について定義する。

## 1. 開発環境 (Development Environment)

Kron OS は TypeScript と Rust を統合したモノレポ構成をとるため、Docker (Dev Containers) による統一された環境を使用する。

### 1.1 必須ツールとバージョン

- **Node.js** (v24.15.0 LTS): フロントエンドおよび GAS のビルド用。
- **pnpm** (v10.x): モノレポのパッケージ管理（Workspace 対応）。
- **Rust** (1.95.0): カーネルロジックの開発用。
- **wasm-pack**: Rust コードを WebAssembly にコンパイルするツール。
- **clasp**: GAS へのデプロイツール。
- **repomix**: AI 連携用のコードパック作成ツール。

### 1.2 ビルドパイプライン (`tools/build`)

フロントエンドと WASM、そして GAS を統合するためのビルド手順は以下の通り。

1. **WASM Build**: `wasm-pack build` を実行し、Rust (`kernel/`) を WASM バイナリと JS グルーコードに変換する。
2. **Inline WASM**: WASM バイナリを Base64 文字列にエンコードし、TS のソースコード内に直接埋め込む。
3. **Frontend Bundle**: esbuild を用いて、UI コード (`web/`) とインライン化された WASM を単一の JavaScript ファイルにバンドルする。
4. **GAS Template Injection**: バンドルされた JS を `terminal.html` の `<script>` タグ内に注入する。
5. **Deploy**: `clasp push` で全資産を GAS プロジェクトへデプロイする。

---

## 2. ランタイム環境と制約の考慮 (Runtime Considerations)

### 2.1 クラウド・ランタイム (Google Apps Script)

- **制約1: 実行時間制限 (最大 6 分 / 1 リクエスト)**
  - **対策**: 計算処理はすべてクライアント（WASM）へオフロードし、GAS 側は純粋な I/O としてのみ機能させる。
- **制約2: 同時実行数制限 (30 件同時リクエストでエラー)**
  - **対策**: メタデータを IndexedDB にキャッシュし、GAS へのリクエスト頻度を最小化する。
- **制約3: CORS と外部リソース読み込みの制限**
  - **対策**: すべてのアセットを 1 つの `terminal.html` にインラインでバンドルし、外部通信を不要にする。

### 2.2 クライアント・ランタイム (Web Browser + WASM)

- **考慮1: メインスレッドのブロック (UI フリーズ)**
  - **将来の展望**: 重い処理は Web Worker 内に WASM をロードして実行する非同期アーキテクチャを検討する。
- **考慮2: ブラウザストレージの永続性 (IndexedDB)**
  - **対策**: 重要なユーザーデータは必ず GAS を経由して Google Drive (`/mnt/gdrive`) へ永続化する。

## 3. テストスタック (Testing Stack)

Kron OS の品質を担保するため、以下の多層的なテスト環境を構築する。

### 3.1 ユニット・統合テスト

- **Kernel (Rust)**: `cargo test` & `wasm-bindgen-test`
  - VFS ルーティングロジック、シェルパーサー、バイナリコマンドの純粋論理を検証。
- **Web (TypeScript)**: `Vitest` & `Testing Library`
  - UI コンポーネントの状態遷移、および各 Adapter のモックテスト。
- **Cloud (GAS)**: `Jest`
  - GAS 固有のオブジェクトをモックし、サーバーサイドロジックを単体検証。

### 3.2 E2E (End-to-End) テスト

- **Tool**: `Playwright`
  - ブラウザを実起動し、ターミナルへの入力から WASM 実行、モックストレージへの反映までの一連のフローをテスト。

---

## 4. 将来的な展望 (Cloud Layer Roadmap)

現在の `cloud/gas` レイヤーは Google Workspace への容易なアクセスのために GAS で実装されているが、将来的にはパフォーマンスとポータビリティを追求し、**Cloud 側の全ロジックも Rust (WebAssembly / Cloudflare Workers 等)** へのリプレイスを計画している。
そのため、現在の `cloud` レイヤーの責務は「API エンドポイント」に限定し、ビジネスロジックの混入を避ける。
