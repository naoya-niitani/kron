# Advisory AI

本ドキュメントは、`kron` が思考補助やノードアップデート時に利用する **ローカル AI・ピア計算・外部 AI／クラウド計算** の種類、用途、使い方、境界制約、縮退時の振る舞いを定義する。
いずれの供給源も「真実源（`kron-core` / `krond`）」ではなく、検証と承認を経て `Trial` へ渡す外周の補助レイヤとする。

全体境界は `architecture.md`、配線は `system.md`、機能要件は `capabilities.md`、画面上の提示は `ui-layout.md`、開発時の AI 運用は `ai-dev-policy.md` を参照する。

## 1. Design Stance

* **提案止まり**：ローカル AI・ピア計算・外部 AI／クラウドの出力はすべて「仮案・ヒント・計算結果」であり、直接の `Commit` 権限を持たない。
* **供給源の等価な扱い**：出自（端末内・近傍ノード・クラウド）に関わらず、同じ秘匿除外・検証ゲート・予算制御を通す。
* **単体生存の優先**：外部 AI やピアが到達不能でも、ローカル推論の停止や決定的ルール＋ `kron` CLI へ縮退して稼働を続ける。

## 2. Topology & Gate Flow

```mermaid
flowchart LR
    subgraph Sources["供給源（外周・非信頼前提）"]
        Local["Local AI<br/>（端末内・小型モデル／要約）"]
        Peer["Peer Compute<br/>（余剰 GPU/CPU・分散検証）"]
        Cloud["External AI / Cloud<br/>（大規模推論・監査／パッチ案）"]
    end

    subgraph Gate["境界ゲート"]
        Reduct["秘匿除外・最小文脈化"]
        Verify["スキーマ・ハッシュ／署名検証"]
        Budget["タイムアウト・予算・縮退制御"]
    end

    subgraph Truth["真実源・制御"]
        Trial["Trial 検証（観測・テスト）"]
        Krond["krond（直列化・Commit / Rollback）"]
    end

    Local --> Reduct
    Peer --> Reduct
    Cloud --> Reduct
    Reduct --> Verify --> Budget
    Budget -.->|仮案のみ| Trial --> Krond
```

## 3. AI & Compute Types, Purposes, and Usage

| 区分 | 主な種類 | 実行場所 | 主な用途 | 送信・共有してよい範囲 | 禁止事項・リスク対策 |
| --- | --- | --- | --- | --- | --- |
| **Local AI** | 小型 LLM、要約・分類モデル、軽量補助 | 自ノード内（隔離ワーカー／別プロセス） | `Notes` 整理、タグ付け、軽量な設定・更新案、オフライン補助 | 外周ドラフト、非機密の観測サマリ | `krond` 同期ループの専有・ブロック |
| **Peer Compute** | 分散ワーカー、余剰 CPU/GPU を持つ近傍ノード | 同一エッジ／メッシュ内の他ノード | 余剰計算の分け合い、テスト・インデックス分散、合意前候補 | 鮮度メタ付きの観測、合意前の候補 | 未検証リモート状態による世代上書き・巻き戻し |
| **External AI / Cloud** | 大規模推論モデル、コード生成／監査 API、重解析 | 外部 API／クラウド基盤 | 大規模なコード／ノード更新案、横断調査、重推論 | 公開仕様、差分、匿名化済み文脈 | 第 3 層（秘匿・監査・刻印）の送出、無検証適用 |

### 3.1 使い分けの目安

* **低遅延・秘匿に近い文脈・オフライン優先** → `Local AI`（ダメなら決定的ルール）
* **手元の余剰を分け合う・民主的な協調** → `Peer Compute`（鮮度切れは即減衰）
* **大規模な改修案・重解析・横断調査** → `External AI / Cloud`（差分限定・検証必須）

## 4. Node Update Lifecycle

1. **収集**：ローカル AI・ピア計算・外部計算から更新案、設定候補、またはパッチを受け取る。
2. **選別・検証**：秘匿除外（第 3 層非送出）と、スキーマ・ハッシュ／署名チェックを通過したものだけを残す。
3. **試行（`Trial`）**：`krond` の直列化経路へ試行として渡し、挙動・テスト・整合を観測する。
4. **確定または復元**：問題なければ `Commit` し、失敗時は `Rollback` する。いずれの場合も単調増加カウンタは巻き戻さない。

## 5. Failure, Degradation & Escape

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Collecting : 提案・計算要求
    Collecting --> Verifying : 候補受領
    Verifying --> TrialReady : 検証通過
    Verifying --> Rejected : 署名・スキーマ不整合
    Collecting --> Suppressed : タイムアウト / 予算超過 / 高負荷
    Rejected --> Idle : 理由を events/CLI へ記録
    Suppressed --> Idle : クールダウン後・再試行可
    Suppressed --> Degraded : 縮退維持（決定的ルールへ切替）
```

* **タイムアウト／予算超過**：該当ソースの要求を打ち切り、別ソースへ切り替えるか空提案とする。
* **検証失敗**：適用を拒否し、診断情報は `events` / `kron` CLI 側へ残す（UI 常時ログには出さない）。
* **縮退（`Degraded`）時**：新規の外部・重推論を抑え、UI の減衰表示と `kron` CLI（`status` / `events` / `--json`）による退避路を維持する。

## 6. Open Items

* モデル選定、量子化、実行バックエンド（CPU / GPU / NPU / 外部ワーカー）の具体値は、Phase 4 以降の計測結果で確定する。
* 署名鍵ローテーションや配信台帳との突き合わせ詳細は、Phase 5 側の仕様へ接続する。
