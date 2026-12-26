# System

`kron` の構成要素がどのように接続され、状態・観測・操作・退避のフローを流すかを定義する。

境界ルールの根拠は `architecture.md`、機能要件は `capabilities.md`、画面配置は `ui-layout.md`、進行順は `plan.md` を参照する。

## 1. Component Wiring

```mermaid
flowchart LR
    subgraph Core["Core Layer"]
        KC["kron-core<br/>状態機械 / 3層境界 / 単調増加カウンタ"]
    end

    subgraph Daemon["Daemon & CLI Layer"]
        KD["krond<br/>常駐・直列化・ソケット管理"]
        CLI["kron CLI<br/>診断・操作・--json 退避"]
    end

    subgraph Outer["Outer / Edge Layer"]
        UI["Desktop UI<br/>メニューバー・RunCat・リング・Notes/Peers"]
        AI["Local AI Worker<br/>隔離推論・提案生成"]
        Mesh["Peer Mesh<br/>余剰・鮮度共有"]
        Ledger["Hash-Chain Ledger<br/>追記検証・永続化"]
    end

    KC <--> KD
    CLI <-->|NDJSON / Unix Socket| KD
    UI <-->|snapshot / 操作要求| KD
    AI -.->|仮案のみ（非同期・隔離）| KD
    Mesh <-->|観測・鮮度フィルタ| KD
    KD -->|追記・整合検証| Ledger

```

## 2. Component Responsibilities

| コンポーネント | 役割 | 保持する状態 | 外部依存・I/O |
| --- | --- | --- | --- |
| **`kron-core`** | `Trial` / `Commit` / `Rollback`、3層境界、決定論的自律評価 | 世代・境界・単調増加カウンタ（純粋ロジック） | なし（UI・ソケット・I/O 非依存） |
| **`krond`** | 単一ライターとしての常駐、要求直列化、二重起動ガード、残留回収 | 稼働中スナップショット、イベントリングバッファ | Unix ソケット（`/run/kron/krond.sock`）、`std` 同期 |
| **`kron` CLI** | 状態照会、操作送信、障害時の退避・診断 | なし（`--json` 出力・終了コードのみ） | `krond` IPC |
| **Desktop UI** | `snapshot` 描画、`RunCat` 演出、`Notes` / `Peers`、`⌘K` 送信 | 表示用キャッシュ・外周メモ（コア状態は非保持） | ブリッジ経由の `snapshot` 受信・要求送信 |
| **Local AI Worker** | 局所推論による提案生成・タイムアウト制御 | 推論コンテキスト・モデル状態 | 隔離プロセス／ワーカー境界（同期ループ遮断禁止） |
| **Peer Mesh** | 近傍ノードの生存・余剰・鮮度交換 | リモート観測キャッシュ（鮮度メタ付き） | ネットワーク／トランスポート層 |
| **Hash-Chain Ledger** | 追記型台帳の検証・スナップショット永続化 | 台帳整合メタ・保存世代 | ストレージ（`ro` / `rw` 分離前提） |

## 3. Primary Flows

### 3.1 観測と描画（`CAP-01`〜`CAP-04`）

1. `krond` が `kron-core` の現在状態から `snapshot`（`phase`、`gen`、`counter`、`load_sample`、`peers`）を組み立てる。
2. UI は `snapshot` を各領域へ反映し、常時ログは出さずに `RunCat` とリングの気配を更新する。
3. 履歴や詳細確認が必要な場合は `kron events` / `kron status` / `--json` へ降りる。

### 3.2 試行・確定・復元（`CAP-05`〜`CAP-07`）

1. `Notes` や Local AI Worker から得た案は、外周の仮案として扱う。
2. `⌘K` または CLI から `trial` / `commit` / `rollback` を送信し、`krond` が直列化して遷移する。
3. `rollback` 時も単調増加カウンタは巻き戻さず、不整合時はエラーを返して状態を維持する。

### 3.3 断絶と縮退（`CAP-08`）

1. ソケット断・タイムアウト・推論過負荷を検知すると、UI は値を捏造せず減衰・未接続表示へ切り替える。
2. Local AI Worker は予算超過時に停止し、決定的ルールへフォールバックする。
3. 画面描画が不能な場合でも、`krond` と `kron` CLI による診断・復旧経路を維持する。

## 4. Runtime Paths & Conventions

* **IPC ソケット**：`/run/kron/krond.sock`（起動時の生存確認と残留回収を前提）
* **開発・検証基盤**：WSL / devcontainer / Rust / QEMU VM（`ro` ルートと揮発ランタイムの分離を視野）
* **同期モデル**：`std` 同期を基本とし、重い推論や外部 I/O は `krond` のメイン遷移ループから切り離す
