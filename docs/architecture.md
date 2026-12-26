# Architecture

本ドキュメントは、`kron` がいかなる状況でも破ってはならない設計境界と不変条件を定義する。
コンポーネント配線やデータフローは `system.md`、機能要件は `capabilities.md`、画面構成は `ui-layout.md`、進行順は `plan.md` を参照する。

## 1. Overall Topology & Boundary Map

Linux カーネルやハードウェア、UI、ローカル AI、エッジ／クラウドのいずれも `kron-core` の真実源を直接書き換えない前提で、境界の外周に配置する。

```mermaid
flowchart TB
    subgraph EdgeCloud["Edge / Cloud Mesh"]
        Peers["独立ノード群（余剰・鮮度・気配の共有）"]
    end

    subgraph Node["Single Node Boundary"]
        subgraph Outer["Outer / Peripheral Layer"]
            UI["Desktop UI<br/>（表示・⌘K・RunCat）"]
            AI["Local AI Worker<br/>（隔離推論・仮案生成）"]
            CLI["kron CLI<br/>（診断・操作・退避）"]
        end

        subgraph Control["Daemon / IPC Boundary"]
            Krond["krond<br/>（単一ライター・直列化・ソケット）"]
        end

        subgraph Core["Core Truth Source"]
            KC["kron-core<br/>（世代遷移・3層境界・単調増加カウンタ）"]
        end

        subgraph OS_HW["OS / Hardware Substrate"]
            Kernel["Linux Kernel / VM<br/>（ro/rw・プロセス・ソケット）"]
            HW["Hardware<br/>（CPU/GPU・メモリ・I/O・クロック）"]
        end
    end

    Peers <-->|鮮度フィルタ・非侵食| Krond
    UI <-->|snapshot / 要求| Krond
    AI -.->|非同期・仮案のみ| Krond
    CLI <-->|NDJSON / 退避路| Krond
    Krond <--> KC
    Krond --- Kernel --- HW

```

## 2. Non-Negotiable Boundaries

* **依存の単方向性**：UI・CLI・ローカル AI・ピア連携・永続化は `kron-core` の契約に従い、`kron-core` は OS/HW・ネットワーク・描画へ依存しない。
* **単一ライター原則**：状態遷移を確定できるのは `krond` の直列化ループのみとし、外部入力やリモート観測からの直接改変を禁じる。
* **不可逆性の保護**：世代（`gen`）を `Rollback` しても、単調増加カウンタや監査・刻印は巻き戻さない。

## 3. Cross-Layer Rules

| 領域 | 許可される関与 | 禁止される関与 | 設計上の狙い |
| --- | --- | --- | --- |
| **Linux / OS** | プロセス管理、`ro`/`rw` 分離、Unix ソケット提供 | カーネル固有前提を `kron-core` へ混入させること | 移植性と起動耐性を保つため |
| **Hardware** | 負荷・時刻・ストレージ I/O の観測と実行基盤 | ハードウェア割込みや計測値による不可逆領域の直書き | 計測ノイズで状態整合を壊さないため |
| **UI** | `snapshot` 描画、外周メモ（`Notes`）、操作要求送信 | UI 側の状態遷移保持、擬似 VFS 実体管理、常時ログ依存 | 描画系が落ちても操作・診断を失わないため |
| **Local AI** | 隔離ワーカーでの仮案生成、タイムアウト・予算制御 | `krond` 同期ループの専有、未検証出力の直接 `Commit` | 推論遅延や揺らぎで OS 応答を止めないため |
| **Edge / Cloud** | ピアの生存・余剰・鮮度の共有、分断時の単体継続 | 他ノード状態による自ノード世代の上書き・巻き戻し | 中央集権化と連鎖障害を防ぐため |

## 4. Failure & Degradation Invariants

* **捏造の禁止**：ソケット切断や取得不能時に、過去値・推測値・リモート観測を「確定した最新状態」として偽装しない。
* **退避路の常設**：UI やローカル AI が停止・縮退しても、`krond` と `kron` CLI（`status` / `events` / `--json`）による確認・復旧経路を維持する。
* **安全側フォールバック**：予算超過や不整合はリトライで塞がず、拒否・エラー返却・縮退（`Degraded`）へ倒す。
