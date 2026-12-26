# Infrastructure

本ドキュメントは、`kron` を動かすための開発・検証環境、OS/VM 境界、ストレージ／ソケット規約、および実装・運用時のガードレールを定義する。

設計境界は `architecture.md`、配線とフローは `system.md`、機能要件は `capabilities.md`、進行順は `plan.md` を参照する。

## 1. Environment & Topology

`kron` の基盤は「軽量な確認ループ」と「本番に近い隔離境界」を両立させるため、ホスト開発環境・デーモン常駐・仮想化／実機基板を分離する。

```mermaid
flowchart TB
    subgraph DevHost["開発・検証基盤"]
        WSL["WSL / devcontainer / Rust toolchain"]
        QEMU["QEMU VM（起動・ro/rw 分離検証）"]
    end

    subgraph Runtime["ノード実行基盤（Linux / OS）"]
        RO["Read-Only Root / 検証済み成果物"]
        RW["揮発・永続分離領域（状態・台帳）"]
        Sock["Unix Domain Socket<br/>/run/kron/krond.sock"]
    end

    subgraph Daemons["制御・外周プロセス"]
        Krond["krond（単一ライター・二重起動ガード）"]
        CLI["kron CLI（status / events / --json）"]
        UI["Desktop UI / Advisory Workers"]
    end

    WSL -->|ビルド・テスト| QEMU
    QEMU --> RO
    QEMU --> RW
    Krond <--> Sock
    CLI <--> Sock
    UI <--> Sock
    Krond --- RO
    Krond --- RW

```

## 2. Core Guardrails & Operational Rules

| 領域 | ガードレール | 具体的な扱い | 違反時の退避・挙動 |
| --- | --- | --- | --- |
| **デーモン単一化** | 二重起動の防止と残留回収 | `krond` 起動時にソケット生存を確認し、死んだ残留ソケットのみ回収 | 既存稼働中なら起動を拒否し、衝突理由を明示 |
| **要求直列化** | 状態遷移の競合回避 | 同期モデル（`std` 同期等）を基本とし、遷移を 1 本の経路へ集約 | 不整合要求は拒否し、既存スナップショットを維持 |
| **ストレージ分離** | `ro` 基盤と書き込み領域の隔離 | 実行バイナリ／ベース層と、台帳・ドラフト・キャッシュを分離 | 書き込み不能時は `Degraded` へ倒し、捏造しない |
| **退避路の常設** | UI／推論停止時の生存性 | 描画やローカル AI が落ちても `kron` CLI で診断・操作可能にする | `status` / `events` / `--json` で原因切り分け |
| **リソース予算** | 応答性優先の縮退 | 推論・同期・描画に上限を設け、常時ポーリングを避ける | 予算超過時は外周処理を抑制し、決定的経路へ切替 |

## 3. Runtime Conventions

* **IPC ソケット**：`/run/kron/krond.sock` を基準とし、権限・ライフサイクルをデーモン側で管理する。
* **出力・診断**：人間向け表示と機械可読出力（`--json`）を分け、ログの常時画面占有を避ける。
* **マイクロ反復**：基盤周りの変更は 15〜30 分単位に区切り、テスト 1 本または境界確認 1 つで完結させる。

## 4. Non-Negotiable Constraints

1. **不可逆領域の保護**：世代（`gen`）の復元や再起動を経ても、単調増加カウンタや監査・刻印を巻き戻さない。
2. **外周の非侵食**：UI・ローカル AI・外部計算・ピア観測は、検証と承認なしでコアの確定状態へ書き込まない。
3. **嘘をつかない縮退**：取得不能・切断・検証失敗時は、過去値や推測値を「最新状態」として偽装しない。
