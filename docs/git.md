# Git Workflow and Commit Rules

## 1. Purpose

15〜30 分単位の短い開発サイクルでも履歴を追いやすくし、未検証の変更が基準ブランチへ混ざるのを防ぐための運用ルールを定める。

## 2. Branch Strategy

* **`main`**：検証を通過した安定基準。直接作業は行わない。
* **`develop`**：統合・開発の主軸。小さな作業ブランチをここから切り、確認後に戻す。
* **`feat/<topic>` / `fix/<topic>` / `test/<topic>`**：1 目的の作業ブランチ。
* **`spike/<topic>`**：実験・寄り道用。不要になったら破棄し、知見だけ `docs/` や本流へ移す。
* **`stg`（任意）**：リリース前検証を設ける段階でのみ運用する。

## 3. Commit Rules

* 形式：`type(scope): summary`（`feat` / `fix` / `test` / `chore` / `docs` / `spike`）
* 1 コミット＝1 つの意味ある変化。秘密情報・重量物・ローカル絶対パスは除外する。
* Rust 変更時は `cargo test --workspace`、文書整理時は参照リンクの整合を確認してからコミットする。

## 4. Hooks and CI（任意・段階導入）

* **ローカルフック**：`commit-msg` 等の軽量チェックに留め、重いテストやビルドは固定しない。
* **CI（`.github/workflows/`）**：`cargo test`、`cargo fmt --check`、`cargo clippy` を基本とし、過剰なマトリクスは避ける。
