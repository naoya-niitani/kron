# Git Workflow and Commit Rules

## 1. Purpose

15〜30 分単位の短い開発サイクルでもコミット履歴を追いやすくし、未検証の実験や壊れた状態が基準ブランチに混ざるのを防ぐための Git 運用ルールを定める。

---

## 2. Branch Strategy

ブランチは長く持たず、15〜30 分の小さな対象単位で切って早めに整理・統合する。

```mermaid
gitGraph
    commit id: "init"
    branch develop
    checkout develop
    branch feat/monotone-counter
    checkout feat/monotone-counter
    commit id: "feat: add counter struct"
    commit id: "test: add rollback guard"
    checkout develop
    merge feat/monotone-counter id: "merge feat"
    branch stg
    checkout stg
    merge develop id: "merge to stg"
    checkout main
    merge stg id: "release to main"
    checkout develop
    branch spike/boot-test
    checkout spike/boot-test
    commit id: "spike: minimal boot check"

```

| ブランチ | 命名規則 | 役割・運用ルール |
| --- | --- | --- |
| **本番・安定基準** | `main` | 検証・統合を通過した安定状態を保つ。直接の作業や実験は行わない |
| **統合・開発基準** | `develop` | 機能追加やテストの統合先。15〜30 分単位で切った作業ブランチをここから分岐し、確認が取れたら戻す |
| **ステージング・検証基準** | `stg` | まとまった単位での動作確認・リリース前検証用。`develop` から切り出し、検証完了後に `main` へ反映する |
| **作業ブランチ** | `feat/<topic>`, `fix/<topic>`, `test/<topic>` | 1 つの機能・修正・テスト検証ごとに切る。1 セッション（15〜30 分）の区切りでコミットする |
| **実験・寄り道ブランチ** | `spike/<topic>` | 思いつきや環境・起動の試行錯誤用。既存土台を壊す恐れがあるときや依存が増えそうなときに使う。不要になったら破棄し、有効な知見だけ `docs/` や本流へ移す |

### ブランチ運用のポイント

* **個人・短時間開発では抱え込みすぎない:** `develop` / `stg` / `main` の役割を分けつつも、15〜30 分の作業でブランチの行き来やマージ待ちが重くならないよう、小さな単位でテンポよく進める。
* **1 ブランチ 1 目的:** 無関係な修正や大きな実験を同じブランチに混ぜない。放置された `spike/*` や作業ブランチは定期的に棚卸し・整理する。

---

## 3. Commit Rules

### 3.1 コミットメッセージ形式

`type(scope): summary` の形式で簡潔に記述する。

| `type` | 用途 | 例 |
| --- | --- | --- |
| `feat` | 機能・モジュール・状態遷移の追加 | `feat(counter): add monotonic counter guard` |
| `fix` | 不具合・境界チェック・設定の修正 | `fix(boundary): prevent counter rollback` |
| `test` | 単体テスト・検証シナリオの追加／更新 | `test(counter): verify non-decreasing on rollback` |
| `chore` | ビルド設定・コンテナ・依存・ツール周りの整備 | `chore(env): add node devcontainer config` |
| `docs` | `docs/` 配下の設計・計画・運用文書の更新 | `docs(git): add ai commit message workflow` |
| `spike` | 実験・仮説検証用の暫定コミット | `spike(boot): try minimal init flow` |

### 3.2 AI にコミットメッセージを出力させる流れ

1. **差分と文脈を絞る:** ステージ済みの変更（`git diff --cached`）または対象ファイルの変更と、今回の作業意図（1〜2 行）を用意する。
2. **フォーマットを指定して出力させる:** `type(scope): summary` に従い、1 行目（件名）と必要に応じた短い理由・補足だけを返させる。
3. **人間が最終確認する:** 実際の変更内容とズレていないか、1 コミットに複数の関心事が混ざっていないかを確認し、必要なら削って採用する。

### 3.3 AI へ渡す入力フォーマット（例）

```text
次の変更に対するコミットメッセージ案を出力してください。

形式:
- 1行目: type(scope): summary（英語・小文字・命令形・50〜72文字目安・末尾ピリオドなし）
- 必要時のみ: 空行のあとに「なぜ変えたか」を1〜2行で簡潔に補足（日本語可）
- 候補は最大2つまで。前置きや解説は不要。

許可する type:
feat | fix | test | chore | docs | spike

作業意図:
<15〜30分でやった目的を1行で書く>

差分（git diff --cached）:
<差分を貼り付ける>

```

### 3.4 コミットの粒度和禁止事項

* **1 コミット＝1 つの意味ある変化:** 実装と無関係な整形や大量の未検証コードをまとめてコミットしない。AI の提案を見て「変更が大きすぎる」と気づいたら、コミットを分割する。
* **秘密情報・重量物の混入禁止:** `.env`、秘密鍵、ローカル固有の絶対パス、巨大なモデル／ビルド成果物はコミットしない（`.gitignore` で除外する）。
* **コミット前の確認:** Rust コード変更時は `cargo test`（または対象テスト）を実行してからコミットする。

---

## 4. `.husky` (Local Git Hooks)

ローカルでのコミットやプッシュ時に走るフックは、**15〜30 分の短い作業を妨げない軽量・高速なもの**に留める。

| 配置・対象 | 役割 | 運用上の注意 |
| --- | --- | --- |
| **`.husky/commit-msg`** | コミットメッセージ形式（`type(scope): summary` 等）の最低限のチェック | 厳格すぎて小さな作業や `spike` コミットを止めないよう、必要最小限のルールにする |
| **その他のフック** | 重いテストや長時間かかるビルドはローカルフックに固定しない | 毎回遅くなると手が止まるため、重い検証は CI（`.github`）や明示的なコマンド実行に任せる |

---

## 5. `.github` (CI and Automation)

リポジトリ上の自動化・チェック基盤は `.github` 配下で管理し、手元環境の抜け漏れを補完する。

| 配置対象 | 主な用途 | 運用上の注意 |
| --- | --- | --- |
| **`.github/workflows/`** | `cargo test`、`cargo fmt --check`、`cargo clippy` などの自動検証 | 初期段階から過剰なマトリクスや長時間のジョブを増やさず、まず素早く通る基本チェックから始める |
| **`.github/dependabot.yml`** | 依存クレートやアクション・コンテナ関連の更新通知／PR | 頻繁な更新 PR でノイズが増えすぎないよう、頻度や対象を絞って運用する |
