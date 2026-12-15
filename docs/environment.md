# Environment

## 環境設計の基本方針
`kron` の開発環境は、**「どこでも同じ条件で再現できること」**と**「15〜30分のマイクロ反復を止めない軽快さ」**の両立を基準に構成します。

- **軽量で高速なフィードバックループ**：初期段階では重い依存や複雑なビルド手順を避け、保存・テスト・対話 CLI（REPL）実行が数秒〜瞬時に完結する状態を保ちます。
- **開発環境とノード実行環境の統合**：`kron-node` コンテナ（`infra/docker/node/Dockerfile` と `.devcontainer/devcontainer.json`）上で Rust ワークスペースを直接ビルド・テスト・実行し、キャッシュとボリュームの永続化によって再ビルド待ちを抑えます。
- **Linux カーネル VM は段階導入**：`kron_core` の状態モデル・世代遷移・3 層データ境界や、`cli` の対話シェルおよび `/proc/loadavg`・`/proc/meminfo` 連携を検証する段階では Linux カーネルの VM は不要とし、実際のカーネル API やカーネル機構を直接叩く段階になった際に検討します。
- **エディタ・改行・静的解析の統一**：ツール側の設定ファイルで書式や改行コードを固定し、環境差による無意味な差分を防ぎます。

## 環境トポロジー

```mermaid
flowchart LR
    subgraph Dev["DevContainer / Node 環境（kron-node）"]
        Editor["VS Code / Editor<br/>.vscode & .editorconfig"]
        Toolchain["Rust Toolchain + rust-src<br/>rust-toolchain.toml (Edition 2024)"]
        Cache["永続ボリューム<br/>Cargo キャッシュ / ~/.vscode-server"]

        subgraph Repo["ワークスペース（kron）"]
            Core["kron_core<br/>世代遷移・3層境界・単体テスト"]
            CLI["cli<br/>対話シェル・基本コマンド・/proc 連携"]
        end

        Proc["Linux /proc<br/>/proc/loadavg・/proc/meminfo"]
    end

    NodeImg["infra/docker/node/Dockerfile<br/>+ .dockerignore"] -.->|コンテナ定義| Dev
    Editor --> Toolchain
    Toolchain --> Cache
    Toolchain --> Core
    Toolchain --> CLI
    CLI --> Core
    CLI -.->|観測サンプル取得| Proc
```

## ツールチェーンと品質基準

| 項目 | 基準・ツール | 目的 |
| --- | --- | --- |
| **言語・Edition** | Rust（`rust-toolchain.toml` で固定 / `edition = "2024"`、`rust-src` 導入済み） | 開発者・コンテナ間でコンパイラと標準ライブラリの挙動を一致させる |
| **ワークスペース** | `kron_core` と `cli` の 2 クレート構成（ルート直下配置） | UI 非依存の核と対話シェル・最小インターフェースを分けつつ、ビルド対象を最小に保つ |
| **整形・文字コード** | `rustfmt` / `.editorconfig` / `.gitattributes` | UTF-8・LF 改行・インデントを自動統一し、環境差による差分を防ぐ |
| **静的解析** | `cargo clippy` | 冗長な記述や潜在的なバグを早い段階で検出する |
| **自動テスト** | `cargo test` | 単調増加カウンタ、世代遷移、3 層データ境界のロールバック挙動を 15〜30 分単位で検証する |

## 設定ファイルと役割一覧

| パス | 役割 | 運用ルール |
| --- | --- | --- |
| **`Cargo.toml`** | ワークスペース全体と共通メタデータ（`version` / `edition` / `license`）の定義 | メンバは `kron_core` と `cli` を基本とし、不要なクレート分割を増やさない |
| **`rust-toolchain.toml`** | 使用する Rust ツールチェーンとコンポーネント（`rust-src` 等）の固定 | バージョン更新時はビルドと全テストの通過を確認してから反映する |
| **`.devcontainer/devcontainer.json`** | `kron-node` コンテナベースの開発環境と永続ボリューム定義 | `~/.vscode-server` や Cargo キャッシュ等を永続化し、再起動時のセットアップ時間を抑える |
| **`.vscode/settings.json` / `extensions.json`** | 推奨拡張機能（`rust-analyzer` 等）と保存時フォーマット設定 | エディタ固有の個人設定は持ち込まず、チーム共通の最小設定に留める |
| **`.editorconfig` / `.gitattributes`** | 改行コード（LF）・末尾改行・インデント幅の統一 | OS（Linux / macOS / Windows）をまたいでも差分が出ない状態を維持する |
| **`infra/docker/node/Dockerfile`** | `kron-node` 最小ノード検証イメージの定義 | 検証に必要な最小構成を保ち、`.dockerignore` で不要なビルドコンテキストを除外する |
| **`.dockerignore`** | Docker ビルド時の除外対象定義 | ビルド対象外ファイルやキャッシュの混入を防ぎ、イメージビルドを高速化する |

## 15〜30分反復の基本コマンド

日常のマイクロ反復では、主に次の軽量コマンドでサイクルを回します。

| 用途 | コマンド | 確認するポイント |
| --- | --- | --- |
| **単体テスト実行** | `cargo test --workspace` | `kron_core` の状態遷移・単調増加・3 層境界のロールバック挙動が壊れていないか |
| **対話シェル・単発実行** | `cargo run -p cli` | `pwd` / `ls` / `cd` / `cat` / `stat` / `tree` / `find` / `trial` / `commit` / `rollback` / `sample-load` / `sample-mem` / `events` / `peers` / `autonomy` が意図通り動くか（詳細は [`command.md`](./command.md)） |
| **静的解析チェック** | `cargo clippy --workspace --all-targets` | 警告や不自然な実装が残っていないか |
| **フォーマット確認** | `cargo fmt --check` | コード書式が統一されているか |

## 依存追加・環境変更のガードレール

* **`kron_core` の低依存を最優先する**：`kron_core` に外部クレートを足す際は、「標準ライブラリだけで書けないか」「コンパイル時間やバイナリサイズを不必要に増やさないか」を先に確認します。
* **UI・描画依存の早期導入を避ける**：重い GUI フレームワークやグラフィックス依存は、必要性が明確になるまで導入せず、まずは軽量なターミナル対話シェル（REPL）で検証します。
* **コンテナイメージとキャッシュの肥大化を防ぐ**：`infra/docker/node/Dockerfile` と `.dockerignore` で最小構成を保ち、キャッシュやエディタ状態は永続ボリュームへ逃がします。
* **Linux カーネル VM は目的が生じてから導入する**：現状の `kron-node` コンテナ（および `/proc` 連携）で十分な検証段階では VM を追加せず、カーネル固有の検証フェーズに入ってから導入します。
