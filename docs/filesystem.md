# kron 仮想ファイルシステム仕様

`kron` の `cli` クレートにおける仮想ファイルシステム（VFS）のディレクトリ階層、パス配置、読み書き・ライフサイクル特性、および最小ブート・サービス・UI 入口との対応関係を定義します。
最小ブート・サービス・UI 入口の詳細仕様は [`boot-and-ui.md`](./boot-and-ui.md)、モジュール分割と将来構想は [`architecture.md`](./architecture.md)、コマンド一覧や REPL ショートカットは [`command.md`](./command.md)、システム全体像は [`system.md`](./system.md) を参照してください。

## 1. 基本方針

- **Debian GNU/Linux（FHS）に倣う**: ルート `/` 直下には一般的な Linux ディレクトリを並べ、既存の独自フラット階層（`/state`、`/layers`、`/peers` 等）から移行して、Linux 管理者・開発者にとって直感的な配置とします。
- **ライフサイクル差をディレクトリ境界に載せる**: 設定（`/etc/kron`）、実行時・代謝・サービス・UI（`/run/kron`）、世代・3層境界・ピア状態（`/var/lib/kron`）、イベント・ログ（`/var/log/kron`）、一時領域（`/tmp`）を性質ごとに分けます。
- **段階的な肉付け**: Debian 標準ディレクトリは最初から最小限の骨格を用意し、最小ブート・サービス起動・UI 入口の進展に合わせて段階的に中身を充実させます。

## 2. ルート `/` 直下のディレクトリ構成

Debian の標準階層に合わせ、ルート `/` 直下に以下のディレクトリを配置します。

| パス | 位置づけ・備考 |
| --- | --- |
| `/` | 仮想ファイルシステムのルート |
| `/bin` | 基本コマンド配置イメージ（`usr/bin` 相当の互換・参照枠） |
| `/boot` | 最小 Linux ブート・カーネル／起動段階の参照枠 |
| `/dev` | デバイス／端末／入出力の入口イメージ |
| `/etc` | システム設定・`kron` 設定（`/etc/kron`） |
| `/home` | 一般ユーザー作業領域のイメージ |
| `/lib` | 共有ライブラリ配置イメージ（`usr/lib` 相当） |
| `/lib64` | 64-bit ライブラリ配置イメージ（`usr/lib64` 相当） |
| `/media` | リムーバブルメディアのマウントポイント枠 |
| `/mnt` | 一時マウントポイント枠 |
| `/opt` | 追加パッケージ・拡張コンポーネント枠 |
| `/proc` | アプリ内 VFS 上の観測ソース入口（`loadavg`, `meminfo`；実 OS の `/proc` とは独立した抽象表現） |
| `/root` | 管理者（`root`）作業領域のイメージ |
| `/run` | 実行時状態・揮発データ・`kron` ランタイム（`/run/kron`） |
| `/sbin` | システム管理コマンド配置イメージ（`usr/sbin` 相当） |
| `/srv` | サービス提供データ枠 |
| `/sys` | カーネル・デバイス・ブート／ハードウェア状態の参照枠 |
| `/tmp` | セッション内一時作業領域（`touch` / `write` / `rm` / `reset`） |
| `/usr` | ユーザー向けプログラム・データ階層 |
| `/var` | 可変データ（`/var/lib/kron`, `/var/log/kron`） |

## 3. `kron` の主要パスとデータ境界・ライフサイクル

既存の `kron_core` 状態と 3 層データ境界、ならびにブート・サービス・UI 状態を、FHS 階層へ次のように割り当てます。

### 3.1 `/etc/kron`（設定・ポリシー系）

| パス | 種別 | 概要 | 書き込み・変更時の挙動 |
| --- | --- | --- | --- |
| `/etc/kron/node_id` | エントリ | ノード識別子 | 読み取り専用（変更不可） |
| `/etc/kron/autonomy` | エントリ | 自律ポリシー閾値（`overload_threshold`, `peer_stale_window`, `offload_load_threshold`） | ポリシー指定・確認の基準値 |

### 3.2 `/run/kron`（実行時状態・代謝・ブート／サービス／UI 系）

| パス | 種別 | 概要 | 書き込み・変更時の挙動 |
| --- | --- | --- | --- |
| `/run/kron/healthy` | エントリ | ノードの健全性（`true` / `false`） | `write` で更新可能（単調増加カウンタは巻き戻らない） |
| `/run/kron/monotonic_counter` | エントリ | 単調増加カウンタ（不可逆・第3層相当） | 読み取り専用（巻き戻し禁止、`rollback` 時も前進） |
| `/run/kron/load_sample` | エントリ | 現在の代謝負荷サンプル（第2層：代謝） | `write` / `sample-load` / `sample-mem` で更新、`rollback` や `reset` でクリア |
| `/run/kron/autonomy` | エントリ | 最新の自律評価アクションと理由 | 現在のノード・ピア状態に基づく評価結果を表示 |
| `/run/kron/boot` | エントリ | 最小ブート段階（`Init` / `KernelInit` / `VfsMounted` / `ServicesStarting` / `UiReady` / `Ready` / `Degraded` / `Failed` / `ShuttingDown` / `Stopped`） | ブートシーケンスの進行・縮退・停止状態を保持（詳細は [`boot-and-ui.md`](./boot-and-ui.md)） |
| `/run/kron/services` | ディレクトリ | 最小サービス群（`kron-core`, `telemetry`, `autonomy`, `ui`）の状態 | 各サービスの起動・停止・再起動・失敗状態を反映 |
| `/run/kron/ui` | エントリ | UI 入口状態・モード（`cli` / 将来追加する `tui`・`desktop` 等） | 現在のアクティブ UI 入口と利用可能状態を表示 |

### 3.3 `/var/lib/kron`（世代・3層境界・ピア観測系）

| パス | 種別 | 概要 | ロールバック・遷移時の挙動 |
| --- | --- | --- | --- |
| `/var/lib/kron/generations/phase` | エントリ | 世代フェーズ（`Stable` / `Trial` / `Rollback`） | `rollback` 完了後は `Stable` へ戻る |
| `/var/lib/kron/generations/committed` | エントリ | 確定済み世代番号 | `commit` で前進、`rollback` では巻き戻らない |
| `/var/lib/kron/generations/trial_mode` | エントリ | 試行モード名 | `trial` 開始時に設定、`rollback` で直前確定状態へ復帰 |
| `/var/lib/kron/layers/profile` | エントリ | 世代連動プロファイル（第1層） | `rollback` で直前確定プロファイルへ復元 |
| `/var/lib/kron/layers/secret_fingerprint` | エントリ | 秘匿・不可逆指紋（第3層） | 読み取り専用・不変（`rollback` や `reset` でも不変） |
| `/var/lib/kron/peers` | ディレクトリ | 観測されたピアノード群（`/var/lib/kron/peers/<peer_id>`） | 観測シーケンス（`last_seen_seq`）から経過・鮮度（`stale`）を算出 |

### 3.4 `/var/log/kron`（イベント・ログ系）

| パス | 種別 | 概要 | 挙動 |
| --- | --- | --- | --- |
| `/var/log/kron/events/latest` | エントリ | 直近に記録されたイベント | イベント記録時に更新 |
| `/var/log/kron/events/count` | エントリ | 現在バッファに保持しているイベント数 | `ls` / `stat` で `capacity`・`dropped` とあわせて確認可能 |
| `/var/log/kron/events/list` | エントリ | 保持中イベントの一覧 | `events` コマンドの履歴と整合 |

### 3.5 `/proc` と `/tmp`

| パス | 種別 | 概要 | 挙動 |
| --- | --- | --- | --- |
| `/proc/loadavg` | エントリ | Linux ロードアベレージ観測ソース | `sample-load` / `cat` で読み取り |
| `/proc/meminfo` | エントリ | Linux メモリ情報観測ソース | `sample-mem` / `cat` で読み取り |
| `/tmp` | ディレクトリ | セッション内スクラッチ領域（`/tmp/<name>`） | `touch` / `write` / `rm` / `reset` で操作可能 |

## 4. パス解決とエラー規約

- **パス解決**: 先頭 `/` があれば絶対パス、なければ現在の仮想カレントディレクトリ（`cwd`）からの相対パスとして解決し、`.` と `..` を正規化します（`/` より上には上がりません）。
- **読み取り専用・不可逆エントリへの書き込み**: `/run/kron/monotonic_counter`、`/var/lib/kron/layers/secret_fingerprint`、`/etc/kron/node_id` などへの不正な `write` や `rm` は拒否し、エラーメッセージと非ゼロ終了コードを返します。
- **存在しないパス**: `cd`、`cat`、`ls`、`stat`、`rm` に存在しないパスを渡した場合はエラーとし、状態を変更しません。

## 5. 最小ブート・サービス起動・UI 入口への接続

- **ブート → サービス → UI**: 最小ブート段階が進むにつれて `/run/kron/services` 配下のサービスが起動し、最終的に `/run/kron/ui` の UI 入口へ到達するモデルとします（詳細は [`boot-and-ui.md`](./boot-and-ui.md)）。
- **CLI の位置づけ**: 現在の対話シェル（REPL）および単発コマンド実行は、最小環境でも動作する標準 CUI 入口として位置づけ、将来的な端末 UI や軽量デスクトップ UI 入口も `/run/kron/ui` と同じ状態モデルを参照できるようにします。
