# UI Layout Specification (Familiar Desktop & Node Field)

![kron 空間キャンバス UI 案](./assets/ui-canvas.jpeg)

## 1. Purpose and Stance

`kron` のデスクトップ画面仕様を定義する。従来の OS で慣れ親しんだメニューバー・アイコン列・浮遊ウィンドウ・ドックの枠組みを維持しつつ、背景の同心円ノードリング、負荷連動の `RunCat`、単調増加カウンタの刻印によって、独立ノードと分散協調の気配を静かに伝える。

常設のログ列や監視ダッシュボードは画面から外し、イベント履歴や詳細診断は `krond` および `kron` CLI へ委譲する。

### 1.1 境界原則

* **状態非保持・非遷移**：UI は `krond` の `snapshot` 描画と操作要求の送信に徹し、状態遷移、3 層データ境界の判定、擬似 VFS 管理を持たない。
* **自己空間と非侵食**：他ノードの観測や余剰を可視化しても、自ノードの `Commit` や不可逆領域を直接書き換えない。
* **縮退時の退避路**：ソケット切断や描画劣化時は捏造せず、短い状態表示と `kron` CLI（`status` / `events` / `--json`）への退避を案内する。
* **外周スロット化**：ユーザー独自の拡張やローカル AI の表現は、コアの枠を壊さないトグル可能な外周レイヤとして扱う。

---

## 2. Layer & Responsibility Structure

```mermaid
flowchart TB
    subgraph CoreBoundary["コア／デーモン境界（真実源）"]
        Krond["krond<br/>snapshot / events / 状態遷移"]
    end

    subgraph Bridge["外周ブリッジ"]
        IPC["NDJSON / 共有操作口<br/>（未確定項目の明示）"]
    end

    subgraph DesktopUI["デスクトップ UI レイヤ（表示・要求送信のみ）"]
        Bar["トップメニューバー<br/>phase / gen / load + RunCat / counter"]
        Field["背景ノードフィールド<br/>同心円リング・ピア接続線"]
        Icons["左アイコン列<br/>起動・退避の入口"]
        Windows["浮遊ウィンドウ<br/>Notes / Peers（外周・観測）"]
        Dock["下部ドック<br/>⌘K / レイヤ切替 / 不可逆要約"]
    end

    Krond <-->|snapshot / 要求| IPC
    IPC --> Bar
    IPC --> Field
    IPC --> Windows
    IPC --> Dock
    Icons -.->|起動・CLI 退避| Windows

```

---

## 3. Desktop Structure

| 要素 | 配置 | 主な役割 | 境界・縮退上の注意 |
| --- | --- | --- | --- |
| **トップメニューバー** | 最上部（極細） | `kron`、`phase` / `gen`、負荷バッジ＋`RunCat`、接続ソケット表示、時刻、単調増加カウンタ、`⌘K` 入口 | 単調増加カウンタは巻き戻し不可として扱い、切断時は未接続表示へ切替 |
| **デスクトップアイコン列** | 左端 | `Node (local)`、`Drafts`、`Peers`、`Timeline`、`Terminal`、`Storage`、`Trash` の入口 | 擬似 VFS を持たず、実環境・CLI・外周ビューへの導線に留める |
| **背景ノードフィールド** | キャンバス全面 | 自ノード核を中心とする同心円リングとピア接続線（余剰・負荷・鮮度の気配） | 常時ログ行は出さず、`reduced-motion` 時は静止または段階更新 |
| **浮遊ウィンドウ** | 中央〜右下 | 個人の思考を書く `Notes`、接続ノードの最小一覧を出す `Peers` 等をオンデマンド配置 | コア状態と混同しないよう、ドラフト／`Trial` 差分は外周データとして分離 |
| **下部ドック** | 最下部（1 行） | `⌘K`、記憶・思考・連鎖・世代・調律の入口、カウンタと不可逆性の要約 | 幅狭時は情報量を絞り、操作ボタンの乱立を避ける |

---

## 4. `snapshot` Mapping & Ambient Feedback

| 画面要素 | 主な参照対象（論理） | 表示・フォールバック方針 |
| --- | --- | --- |
| **トップメニューバー** | `phase`, `gen`, `counter`, `load_sample`, ソケット接続状態 | 未接続時は値を捏造せず再接続待ち／CLI 確認を表示 |
| **`RunCat`** | `load_sample`（外周演出） | 負荷に連動してリズムを変化させ、`reduced-motion` 時は静止・段階更新 |
| **背景ノードフィールド** | 自ノード核、`peers` の生存・余剰・鮮度 | 分断・遅延時は線やリングを減衰させ「古い観測」として扱う |
| **浮遊ウィンドウ（`Notes` / `Peers`）** | ローカル文書、`Trial` 差分メタ、`peers` 要約 | 同期完了や試行中ステータスのログ列は常時表示しない |
| **下部ドック** | `counter` 要約、パレット／レイヤ切替 | 異常時は中央モーダルで塞がず、短い診断文で退避を促す |

---

## 5. State-Driven Behavior

```mermaid
stateDiagram-v2
    [*] --> Stable : snapshot 受信
    Stable --> Trial : 試行レイヤ展開（差分・commit/rollback 導線）
    Trial --> Stable : 確定または復元
    Stable --> Degraded : 過負荷・鮮度低下（リング減衰・推論停止示唆）
    Degraded --> Disconnected : ソケット断・タイムアウト（CLI 退避案内）
    Disconnected --> Stable : 再接続・snapshot 同期

```

* **`Stable`（平常）**：余白とリングの静かな呼吸を優先し、`Notes` と `Peers` を最小限で表示する。
* **`Trial`（試行中）**：ドラフト側の差分マーカーや `commit` / `rollback` 導線を文脈上へ浮かび上がらせる。
* **`Degraded`（縮退）**：中央モーダルで塞がず、ピア表示の減衰と短い警告で負荷・分断を知らせる。
* **`Disconnected`（切断）**：UI 側で状態を補完せず、ソケット状態と `kron` CLI による確認を案内する。
