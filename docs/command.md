# kron コマンド仕様（CLI / `krond` クライアント）

本ドキュメントは、`rootfs.ext4`（本丸 OS）上で常駐する `krond` デーモンと通信する `kron` CLI のコマンド体系、出力モード、終了コード規約、および `vfs.rs` / `commands.rs` 廃止後の責務境界を定義します。ブート設計は [`vm-architecture.md`](./vm-architecture.md)、ワイヤ契約は [`krond-ipc.md`](./krond-ipc.md)、Rust 構成は [`rust-daemon-architecture.md`](./rust-daemon-architecture.md) を参照してください。

---

## 1. 実行モデルと基本原則

* **薄いクライアント**：`kron` はプロセス内に独自状態（`ShellState` や擬似 VFS）を保持しません。すべてのコマンドは Unix ドメインソケット（既定 `/run/kron/krond.sock`、`KRON_SOCK` で上書き可）経由で `krond` に送信されます。
* **単発実行が基本**：`kron [--json] <subcommand> [args...]` として 1 コマンドを送信し、応答を出力して終了します。連続実行（`kron tick 1 && kron status`）でも `krond` 側の状態が維持されます。
* **失敗時の扱い**：`krond` 未起動・タイムアウト・不正引数の場合は暗黙のインメモリフォールバックを行わず、`stderr` に原因を出力して非ゼロ終了コードを返します。
* **OS 標準環境への委譲**：`pwd` / `ls` / `cd` / `cat` / `touch` / `rm` / `echo` / `clear` / `history` などの汎用操作は `vfs.rs` / `commands.rs` から撤去し、BusyBox / Coreutils など OS 側のシェル・ツールへ委譲します。

---

## 2. グローバルオプションと環境変数

| 対象 | 既定値 | 説明 |
| --- | --- | --- |
| `--json` | `false` | テキスト行の代わりに、応答の JSON（または `snapshot` 構造）を `stdout` へ出力します。 |
| `KRON_SOCK` | `/run/kron/krond.sock` | 接続先 Unix ドメインソケットのパス。 |
| `KRON_TIMEOUT_MS` | `2000` | ソケット接続・読み書きのタイムアウト（ミリ秒）。 |

---

## 3. サブコマンド一覧

### 3.1 ノード・世代・観測・イベント系

| コマンド | 構文 | 説明 |
| --- | --- | --- |
| `status` | `kron status` | ノード ID、健全性、フェーズ、確定世代、プロファイル、負荷サンプル、単調増加カウンタを表示します。 |
| `snapshot` | `kron snapshot` | 現在のノード／クラスタ状態と直近イベントをまとめたスナップショットを返します（Web UI / ブリッジ連携向け）。 |
| `tick` | `kron tick [n]` | 単調増加カウンタを進め、`Tick` イベントを記録します（`n` 省略時は `1`、最小 `1`）。 |
| `health` | `kron health [true\|false]` | 引数省略時は現在の `healthy` を返し、指定時は健全性を切り替えて `HealthChanged` を記録します。 |
| `load` | `kron load <u32>` | 負荷観測値（`load_sample`）を記録し、`LoadRecorded` イベントを発行します。 |
| `sample-load` | `kron sample-load` | `/proc/loadavg`（1 分平均）から正規化した負荷値を採取して反映します。 |
| `sample-mem` | `kron sample-mem` | `/proc/meminfo`（`MemTotal` / `MemAvailable`）からメモリ使用率（`0..=100`）を計算して反映します。 |
| `trial` | `kron trial [mode]` | 試行世代（`Trial`）を開始します（省略時は `"default-trial"`）。 |
| `commit` | `kron commit` | 進行中の `Trial` を確定し、世代を進めて `Stable` に戻します。 |
| `rollback` | `kron rollback` | 進行中の `Trial` を破棄し、世代連動データを直前確定値へ戻して `Stable` に戻します。 |
| `events` | `kron events [drain \| [n] [--kind <kind>]]` | `krond` に蓄積されたイベント履歴を表示します（`drain` で取得とバッファ消去）。 |

### 3.2 クラスタ・自律評価系

| コマンド | 構文 | 説明 |
| --- | --- | --- |
| `peers` | `kron peers [stale [window]]` | 登録済みピアの一覧とサマリーを表示します（`stale` 時は鮮度切れのみ、既定 `window=5`）。 |
| `peer-update` | `kron peer-update <id> <true\|false> [gen] [load\|none]` | ピアの健全性・確定世代・負荷サンプルを登録・更新します。 |
| `peer-remove` | `kron peer-remove <id>` | 指定ピアの観測エントリを削除します。 |
| `autonomy` | `kron autonomy [eval\|step] [--overload <u32>] [--stale-window <u64>] [--offload <u32>]` | 自律判断の評価（`eval`）または遷移実行（`step`）を行います。 |

### 3.3 補助系

| コマンド | 構文 | 説明 |
| --- | --- | --- |
| `help` | `kron help` | 利用可能なサブコマンド一覧を表示します。 |

---

## 4. 廃止・移行対象（`vfs.rs` / `commands.rs`）

以下のコマンドは過渡期の擬似シェル実装に属するため、IPC 仕様からは除外します。

* **擬似 VFS・ファイル操作**：`pwd`, `ls`, `cd`, `cat`, `stat`, `tree`, `find`, `touch`, `write`, `rm`, `reset`
* **シェル補助・REPL 装飾**：`echo`, `clear`, `history`, `exit`, `quit`
* **未確定の計画コマンド**：`boot`, `service`, `services`, `ui`（本丸の `init` / サービス管理方針が固まるまで保留）

---

## 5. エラー規約と終了コード

| 事象 | 出力先 | 終了コード目安 |
| --- | --- | --- |
| 引数不足・不正フラグ・未知コマンド | `stderr` | `2` |
| `krond` ソケット未存在／接続拒否／タイムアウト | `stderr` | `1`（または `EX_UNAVAILABLE` 相当） |
| `STATE_CONFLICT`（二重 `trial` 等） | `stderr` | `1` |
| 内部ロック・I/O 障害 | `stderr` | `1` |
