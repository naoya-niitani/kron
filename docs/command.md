# kron コマンド仕様（CLI / 対話シェル）

`kron` の `cli` クレートにおけるコマンド体系、Debian / FHS 準拠の仮想ディレクトリ階層、エラー・終了コード規約、および対話シェル（REPL）のキーボードショートカット・操作仕様を定義します。15〜30分のマイクロ反復で素早く確認・検証できる軽快さを優先します。
仮想ファイルシステムの詳細は [`filesystem.md`](./filesystem.md)、最小ブート・サービス・UI 入口の詳細は [`boot-and-ui.md`](./boot-and-ui.md)、モジュール構成と将来構想は [`architecture.md`](./architecture.md)、システム全体像と PoC 進捗は [`system.md`](./system.md) / [`poc.md`](./poc.md) を参照してください。

## 1. 実行モードと基本原則

* **対話シェル（REPL）モード**：引数なしで `cargo run -p cli` を実行すると起動します。プロンプト `kron:<cwd>> ` を表示し、行単位でコマンドを実行します。
* **単発実行モード**：引数付きでコマンドを渡すと、1回実行して終了します（非ゼロ終了コードが返った場合はそのままプロセス終了コードとして返します）。単発実行と対話シェルは同一の `ShellState` とコマンド実行器を共有します。
* **低オーバーヘッド・シンプル優先**：重い外部依存や複雑なパース仕様を避け、空白区切りのトークン解釈と最小限のエラー出力（標準エラー `stderr`）を基本とします。

## 2. 仮想ファイルシステム（Debian / FHS 準拠）

`kron` の `cli` は、ノード状態、世代遷移、3層データ境界、イベント履歴、ブート／サービス／UI 状態、Linux 観測値、ピア観測状態、一時作業領域を Debian GNU/Linux（FHS）に倣うディレクトリ階層として扱います。詳細は [`filesystem.md`](./filesystem.md) を参照してください。

### 主なディレクトリ・パス構成

```text
/
├── etc/kron/       # 設定・ポリシー（node_id, autonomy）
├── run/kron/       # 実行時状態・代謝・ブート・サービス・UI（healthy, monotonic_counter, load_sample, autonomy, boot, services/, ui）
├── var/lib/kron/   # 世代・3層境界・ピア観測（generations/, layers/, peers/）
├── var/log/kron/   # イベント・ログ（events/latest, events/count, events/list）
├── proc/           # Linux カーネル観測ソース（loadavg, meminfo）
└── tmp/            # セッション内一時作業領域
```

### パス解決ルール

* `/`、`..`、`.`、およびカレントディレクトリ（`cwd`）からの相対パスを解決し、`/` より上には上がりません。
* `cd` はディレクトリ間を移動します。存在しないパスを指定した場合はエラーメッセージを標準エラーへ出力し、`cwd` を維持します。

## 3. コマンド一覧（表形式）

### 3.1 ナビゲーション・参照系

| コマンド | 構文 | 説明 |
| --- | --- | --- |
| `pwd` | `pwd` | 現在の仮想カレントディレクトリを表示します。 |
| `ls` | `ls [path]` | 指定パス（省略時は現在の `cwd`）配下のディレクトリ・エントリ一覧を表示します。 |
| `cd` | `cd [path]` | 現在の仮想ディレクトリを変更します（`..`、``.`、絶対パス、相対パスに対応。引数省略時は `/` へ移動）。 |
| `cat` | `cat <target>` | 指定した状態項目・レイヤ値・エントリ（例：`/run/kron/healthy`、`/run/kron/autonomy`、`/run/kron/load_sample`、`/var/lib/kron/peers/peer-a`、`/tmp/note`）の内容を表示します。 |
| `stat` | `stat [path]` | 指定パスの種別、所属ディレクトリ、ロールバック／破棄／不可逆などの特性を表示します。 |
| `tree` | `tree [path]` | 指定パス（省略時は現在の `cwd`）配下の仮想ディレクトリ階層をツリー表示します。 |
| `find` | `find [path]` | 指定パス（省略時は現在の `cwd`）配下にある仮想エントリ・パスのフルパス一覧を出力します。 |

### 3.2 ファイル／値操作・シェル補助系

| コマンド | 構文 | 説明 |
| --- | --- | --- |
| `touch` | `touch <target>` | `/tmp` 配下に空の一時エントリを作成（既存時は内容を維持して更新）します。 |
| `write` | `write <target> <value...>` | 書き込み可能なエントリ（`/tmp/<name>`、`/run/kron/healthy`（`true\|false`）、`/run/kron/load_sample`（`<u32>`）等）へ値を書き込みます。読み取り専用・不可逆項目はエラーを返します。 |
| `rm` | `rm <target>` | `/tmp` 配下の削除可能な一時エントリを削除します。保護領域はエラーを返します。 |
| `reset` | `reset [target]` | 引数省略または `all` / `/` で `load_sample` と `/tmp` を初期化します。個別対象（`load_sample` / `metabolic` / `/run/kron/load_sample`、`tmp` / `/tmp`、`/tmp/<name>`）の指定にも対応します。 |
| `history` | `history` | これまでに実行したコマンド履歴を番号付きで表示します（`history` 自身は記録しません）。 |
| `echo` | `echo <text...>` | 渡されたテキストを標準出力に表示します。 |
| `clear` | `clear` | ターミナル画面をクリアし、カーソルを左上に戻します。 |
| `help` | `help` | 利用可能なコマンド一覧を表示します。 |
| `exit` / `quit` | `exit` / `quit` | 対話シェルを終了します。 |

### 3.3 ノード・世代・観測・イベント系

| コマンド | 構文 | 説明 |
| --- | --- | --- |
| `status` | `status` | ノードID、健全性、フェーズ、確定世代、プロファイル、負荷サンプル、単調増加カウンタをサマリー表示します。 |
| `tick` | `tick [n]` | 単調増加カウンタを進め、`Tick` イベントを記録します（`n` 省略時は `1` 回、最小 `1` 回）。 |
| `health` | `health [true\|false]` | 引数省略時は現在の `healthy` 値を表示します。`true` / `false` 指定時は健全性を切り替え、`HealthChanged` を記録します。 |
| `load` | `load <u32>` | 代謝データ（`load_sample`）へ任意の `u32` 観測値を記録し、`LoadRecorded` イベントを発行します。 |
| `sample-load` | `sample-load` | Linux `/proc/loadavg`（1分平均ロードアベレージ）を読み取り、正規化した値を代謝データ（`load_sample`）へ反映します。 |
| `sample-mem` | `sample-mem` | Linux `/proc/meminfo` の `MemTotal` と `MemAvailable` からメモリ使用率（`0..=100`）を計算し、代謝データ（`load_sample`）へ反映します。 |
| `trial` | `trial [mode]` | 試行世代（`Trial`）を開始します（`mode` 省略時は `"default-trial"`）。すでに `Trial` 中の場合はエラーを返します。 |
| `commit` | `commit` | 進行中の `Trial` を確定し、`committed_generation` を進めて `Stable` に戻します。 |
| `rollback` | `rollback` | 進行中の `Trial` を破棄し、世代連動データを直前確定値へ戻し、代謝データをフラッシュし、単調増加カウンタを前進させて `Stable` に戻します。 |
| `events` | `events [drain \| [n] [--kind <kind>]]` | `kron_core` に記録されたイベント履歴をシーケンス番号（`seq`）付きで表示します。直近 `n` 件指定、種別フィルタ（`--kind <kind>` / `-k <kind>` / `--kind=<kind>` / `<kind>`: `tick`, `health`, `load`, `trial`, `commit`, `rollback`, `peer`, `autonomy`）、または `drain`（全件取得してバッファを空にする。フィルタ・件数指定との併用不可）に対応します。 |
| `peers` | `peers [stale [window]]` | 登録されたピアノードの一覧とクラスタサマリー（`total` / `active` / `healthy` / `unhealthy` / `stale` / `lowest_load_healthy`）を表示します。`stale` 指定時は鮮度切れ観測のみ表示します（`window` 省略時は `5`）。 |
| `peer-update` | `peer-update <id> <true\|false> [gen] [load\|none]` | ピアノードの健全性・確定世代（省略時 `0`）・負荷サンプル（省略時 `none`）を登録・更新します。 |
| `peer-remove` | `peer-remove <id>` | 指定したピアノードの観測エントリを削除します。 |
| `autonomy` | `autonomy [eval\|step] [--overload <u32>] [--stale-window <u64>] [--offload <u32>]` | 自ノードおよびピアの状態から自律判断を評価（`eval`: 既定）または遷移実行（`step`）します。既定のポリシー閾値は `overload=85`・`stale-window=5`・`offload=40` です。 |

### 3.4 ブート・サービス・UI 入口系（計画・段階導入）

[`boot-and-ui.md`](./boot-and-ui.md) で定義する最小ブート・サービス・UI 入口モデルと連携するコマンド群です。

| コマンド | 構文 | 説明 |
| --- | --- | --- |
| `boot` | `boot [status\|step\|ready\|degrade\|reboot]` | 現在のブート段階の確認、1段階進行、通常運用状態（`Ready`）への進行、縮退（`Degraded`）への遷移、再起動シーケンスを扱います。 |
| `service` / `services` | `services` / `service <name> [start\|stop\|restart\|status]` | 最小サービス群（`kron-core`, `telemetry`, `autonomy`, `ui`）の一覧・状態確認と起動・停止・再起動を行います。 |
| `ui` | `ui [status\|mode <cli\|tui\|desktop>]` | 現在の UI 入口状態・利用可能モードの確認や、選択可能な入口モードへの切替を行います。 |

## 4. エラー規約・終了コード・状態保全

* **エラー分類**：
  * **引数・構文エラー**：未知のサブコマンド、必須引数の不足、不正な数値やフラグ・モード指定。
  * **パス・境界エラー**：存在しないパスへの参照や、読み取り専用・不可逆エントリ（`/run/kron/monotonic_counter`、`/var/lib/kron/layers/secret_fingerprint`、`/etc/kron/node_id` 等）への書き込み・削除要求。
  * **状態遷移・依存関係エラー**：許可されない世代遷移、前提サービス未起動時の起動要求、利用不可 UI モードへの切替要求など。
  * **観測・外部ソースエラー**：`/proc` 読み取り失敗やパース不能時の扱い。
* **出力と終了コード**：エラー時は原因がわかる簡潔なメッセージを標準エラー（`stderr`）へ出力し、単発実行では非ゼロ終了コードを返します。
* **状態保全**：エラー発生時も単調増加カウンタや秘匿／不可逆領域を巻き戻さず、不正な部分更新が残らないよう安全側を維持します。

## 5. 対話シェル（REPL）ショートカット・操作仕様

通常のファイルシステムシェルのように快適に操作できるよう、対話モードでは以下のショートカット・キー操作をサポートする設計とします。

### 履歴ナビゲーション（最優先）

| キー | 動作 | 境界・エッジケースの扱い |
| --- | --- | --- |
| `↑`（上矢印） | 直前に実行したコマンドをさかのぼって入力行へ呼び出します。 | 履歴の先頭（最古）に達したらそれ以上さかのぼらず停止します。 |
| `↓`（下矢印） | 履歴を新しい方向へ進めます。 | 最新履歴より先へ進んだ場合、履歴呼び出し前の入力ドラフト（未入力なら空行）へ戻ります。 |

### 編集・制御ショートカット

| キー | 動作 | 補足 |
| --- | --- | --- |
| `Enter` | 現在の入力行を実行し、履歴に追加して次のプロンプトを表示します。 | 空行・空白のみの場合は実行・履歴追加をスキップします。 |
| `Ctrl + C` | 現在入力中の行をキャンセルして新しいプロンプト行へ移ります。 | プロセスを即座に終了せず、入力途中の取り消しを優先します。 |
| `Ctrl + D` | 入力行が空の状態で押された場合、EOF として扱いシェルを正常終了します。 | 文字が入っていない空行でのみ終了トリガとします。 |
| `Ctrl + L` | 画面をクリアし、現在のプロンプトと入力行を再描画します。 | `clear` と同等の画面クリアを行います。 |
| `Backspace` / `Delete` / `←` / `→` / `Home` / `End` | カーソル位置の移動と文字削除を行います（`Ctrl + A` / `Ctrl + E` も `Home` / `End` として動作）。 | 入力バッファ先頭での `Backspace` や末尾での `Delete` は無視します。 |

### 実装方針（生端末入力とフォールバック）

* Linux TTY 環境での対話モード時は、`termios` を利用した小規模な raw mode ハンドラにより UTF-8 複数バイト文字や `ESC [ ...` / `ESC O ...` エスケープシーケンス（矢印・`Home`・`End`・`Delete`）および `Ctrl + C` / `Ctrl + D` / `Ctrl + L` を外部クレートなしで処理します。
* パイプやリダイレクト（非 TTY 環境）および非 Linux 環境で実行された場合は、`BufRead::read_line` ベースのシンプルな行読み取りへフォールバックし、スクリプトやテストからも安定して扱えます。
