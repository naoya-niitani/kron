# ⏳ Kron (Kron OS)

Kron は、Google Workspace に最適化された、ブラウザ完結型の仮想 Linux 風 WebOS です。
OS のコアロジックを Rust (WebAssembly) に集約し、Google Apps Script (GAS) の制約下で最高のパフォーマンスと操作性を実現する **WASM-First** アーキテクチャを採用しています。

---

## 🛠️ 技術スタック

Kron は最新の LTS ツールチェーンを使用して構築されています。

- **Kernel**: Rust 1.95.0 (WebAssembly)
- **Frontend**: TypeScript 6.0.3 + HTML/CSS
- **Cloud/Backend**: Google Apps Script (clasp)
- **Build System**: Node.js v24.15.0 + esbuild
- **Package Manager**: pnpm v10.x (Workspace 対応)
- **Development**: Docker (Dev Containers) + WSL2

---

## 🏗️ アーキテクチャ

詳細は `docs/` 配下のドキュメントを参照してください。

- **モジュール構造**: 機能をオンデマンドでフェッチし、IndexedDB にキャッシュする仕組み。
- **VFS (仮想ファイルシステム)**: ブラウザメモリ、IndexedDB、および Google Drive を透過的に統合。
- **ハイブリッド環境**: 開発はローカルコンテナで爆速に行い、実行は GAS クラウド上で行います。

### ディレクトリ構造

```bash
kron/
├── kernel/     # 🧠 Core Domain (Pure Rust / WASM)
├── web/        # 🖥️ Client Layer (TypeScript Terminal UI)
├── cloud/      # ☁️ Infrastructure Layer (GAS / Drive API)
├── packages/   # 📦 Shared Assets (共通型定義など)
└── tools/      # 🛠️ Development Tools (ビルド・デプロイ)
```

---

## 🚀 開発の始め方

### 1. 開発環境の起動

VSCode の **Dev Containers** 拡張機能を使用します。

1. プロジェクトを WSL2 上にクローンします。
2. VSCode で開き、コマンドパレットから `Dev Containers: Reopen in Container` を実行します。
3. 4 つのコンテナ（Workspace, Web, Kernel, Cloud）が自動的に立ち上がります。

### 2. 主要なコマンド

ルートディレクトリで実行可能です。

```bash
# 依存関係のインストール
pnpm install

# プロジェクト全体のビルド (Rustコンパイル + JSバンドル)
pnpm run build

# コード整形の実行 (Prettier)
pnpm run format

# GAS へのデプロイ
pnpm run deploy

# AI連携用のコード抽出
pnpm run repomix
```

---

## 🛡️ 品質管理

- **Lint/Format**: ESLint (Flat Config) と Prettier が保存時に自動実行されます。
- **Git Hooks**: husky により、コミット直前に lint-staged が走り、コードの品質が担保されます。
- **Cache**: Rust のビルドを高速化するため sccache が導入されています。

---

## 📄 ライセンス

Copyright (c) 2026 Naoya Niitani. All rights reserved.
