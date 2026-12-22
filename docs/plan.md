# Project Plan

## 1. Purpose and Background

本プロジェクトの目的は、Rust と Linux カーネルを基盤としたノード型 OS および分散・自律システム基盤を、1 回 15〜30 分の短い開発サイクルで無理なく形にすることである。

- **OS としての立ち上がり:** 3 層分離（`initramfs` 入口・`rootfs.ext4` 本丸・ホスト側 Web UI）と本丸常駐デーモン（`krond`）による状態保持へ移行し、画面／デスクトップ UI の土台へつなげる
- **世代管理と 3 層データ境界:** `Trial` / `Commit` / `Rollback` の世代管理と、世代管理対象・代謝データ・ローカル秘匿領域（単調増加カウンタの巻き戻り防止）の分離
- **自律制御・連携・証明:** ローカル AI 推論、過負荷時の自動ブレーキ、ノード間直接通信・余剰共有、ハッシュチェーン台帳・証明、障害注入からの回復

前提・背景・稼働制約の詳細は [`context.md`](./context.md) を参照する。

---

## 2. System Overview

本システムは Linux カーネルを土台とし、本丸 OS（`rootfs.ext4`）上の `krond` デーモンを状態の真実源として、CLI（`kron`）およびホスト側 Web UI から操作・観測する構成とする。

- システム構成・3 層データ境界・主要フロー: [`system.md`](./system.md)
- VM 構成・`switch_root`・3 層分離: [`vm-architecture.md`](./vm-architecture.md)
- Rust デーモン／CLI 責務分割（`std` 同期）: [`rust-daemon-architecture.md`](./rust-daemon-architecture.md)
- `krond` IPC 仕様（Unix ソケット・NDJSON）: [`krond-ipc.md`](./krond-ipc.md)
- アーキテクチャ・クレート境界: [`architecture.md`](./architecture.md)
- コマンド仕様（`kron` クライアント・`--json`）: [`command.md`](./command.md)
- ファイルシステム・ランタイム配置: [`filesystem.md`](./filesystem.md)
- インフラ・`infra/qemu/` スクリプト群: [`infra.md`](./infra.md)
- UI レイアウト設計: [`ui-layout.md`](./ui-layout.md)
- 開発環境・ディレクトリ配置・日常ワークフロー: [`environment.md`](./environment.md)
- AI 駆動開発の進め方・ツール連携: [`ai.md`](./ai.md)

---

## 3. Phases and Milestones

| フェーズ | ゴール | 状態 |
| --- | --- | --- |
| **Phase 1: ブート境界の確立** | `initramfs` → `switch_root` → `rootfs.ext4` で `/usr/local/bin/kron` 起動・応答確認 | **完了** |
| **Phase 2: `krond` 常駐化と CLI 純化** | `std` 同期で `kron-core` / `kron-ipc` / `krond` / `kron` 分離、`/run/kron/krond.sock` による状態保持、`--json` 出力、`vfs.rs` / `commands.rs` 廃止 | **次着手** |
| **Phase 3: ホスト側 Web UI 接続** | スナップショット表示 → `trial` / `commit` / `rollback` / `autonomy` 配線 | Phase 2 並行〜後続 |
| **Phase 4: ベース OS・永続化確定** | 標準コマンド群・パッケージ運用、任意のスナップショット永続化（`rw` / `overlayfs` / 別ディスク）確定 | 保留・土台固め後 |

---

## 4. How We Work

細かい工程表で縛るのではなく、短い時間で手を動かし、確かめたことを次の手につなげる進め方を採る。

| 進め方 | 扱い方 |
| :--- | :--- |
| **15〜30 分のマイクロ反復** | 業務やマネジメントの合間に確保できる時間で、1 回につき小さな完了（「テスト 1 本」「状態遷移 1 つ」「設定 1 つ」「確認 1 つ」など）を作る |
| **ボトムアップ＋仮説検証** | 最初から全体を完成させようとせず、小さなパーツや最小環境から動かし、境界や挙動を確かめながら広げる |
| **柔軟な寄り道・バックログ吸収** | 途中で浮かんだアイデアは歓迎する。15〜30 分で試せて既存土台を壊さない範囲なら小さく試し、重いものは退避する |

---

## 5. Risks and Mitigations

| リスク | 起きやすい状況 | 対策 |
| :--- | :--- | :--- |
| **準備や整理だけで止まる** | 構想や設定を磨き続けてコードや起動検証に入らない | 「動く最小限」を整えたら早めに実装・起動検証の小さなステップへ進む |
| **状態非共有のまま CLI を削る** | `vfs.rs` / `commands.rs` を先に消してしまい、単発実行で状態が消える問題が残る | `krond` ＋ Unix ソケットで `tick 1 && status` の状態維持を確認してから撤去する |
| **残留ソケット・マウント不整合** | 再起動後の `/run/kron/krond.sock` 残存や `ro` マウントでの書き込み失敗 | 起動時の生存確認＋`unlink`、`tmpfs` 上のソケット配置、永続化の段階導入 |
| **ロールバック時の巻き戻り** | 世代を戻したときに単調増加カウンタや秘匿データが逆行・破損する | 3 層境界と単調増加カウンタの保護を早い段階から検証・維持する |
| **初期段階の重さ・複雑化** | 最初から重いローカルモデルやフル機能 GUI を入れて検証が重くなる | 最初は軽量・最小構成（`std` 同期・NDJSON）で経路を通し、動いてから段階的に肉付けする |
