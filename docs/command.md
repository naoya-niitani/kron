# kron コマンド仕様（CLI / 対話シェル）

`kron` の `cli` クレートにおけるコマンド体系、普通のファイルシステムに近い仮想ディレクトリ階層、および対話シェル（REPL）のキーボードショートカット・操作仕様を定義します。15〜30分のマイクロ反復で素早く確認・検証できる軽快さを優先します。
アーキテクチャおよび PoC 進捗の全体像は [`system.md`](./system.md)・[`poc.md`](./poc.md) を参照してください。

## 1. 実行モードと基本原則

* **対話シェル（REPL）モード**：引数なしで `cargo run -p cli` を実行すると起動します。プロンプト `kron:<cwd>> ` を表示し、行単位でコマンドを実行します。
* **単発実行モード**：引数付きでコマンドを渡すと、1回実行して終了します（非ゼロ終了コードが返った場合はそのままプロセス終了コードとして返します）。
* **低オーバーヘッド・シンプル優先**：重い外部依存や複雑なパース仕様を避け、空白区切りのトークン解釈と最小限のエラー出力（標準エラー `stderr`）を基本とします。

## 2. 仮想ファイルシステム（ディレクトリ階層）

`kron` の `cli` は、ノード状態、世代遷移、3層データ境界、イベント履歴、Linux 観測値、ピア観測状態、一時作業領域を普通のファイルシステムに近いディレクトリ階層として扱います。

### ディレクトリツリー

```text
/
├── state/          # ノードの基本状態（node_id, healthy, autonomy, monotonic_counter）
├── generations/    # 世代遷移状態（phase, committed_generation, trial_mode）
├── layers/         # 3層データ境界（profile, load_sample, secret_fingerprint）
├── events/         # kron_core に記録されたイベント列・最新イベント参照
├── proc/           # Linux カーネル観測ソース（loadavg, meminfo）
├── peers/          # 分散ピアノードの観測状態（<peer_id>）
└── tmp/            # 対話シェル・検証用の一時メモ・スクラッチ領域
```

### ディレクトリ一覧と性質

| パス | 種別 | 概要 | 主なエントリ（概念） |
| --- | --- | --- | --- |
| `/` | ルートディレクトリ | 全サブツリー（`state`、`generations`、`layers`、`events`、`proc`、`peers`、`tmp`）の起点 | `state/`, `generations/`, `layers/`, `events/`, `proc/`, `peers/`, `tmp/` |
| `/state` | 状態ディレクトリ | ノードの健全性・自律判断・単調増加カウンタを表す状態群 | `node_id`, `healthy`, `autonomy`, `monotonic_counter` |
| `/generations` | 世代ディレクトリ | 世代フェーズと確定／試行世代の状態 | `phase`, `committed_generation`, `trial_mode` |
| `/layers` | レイヤディレクトリ | 3層データ境界の値と性質を表すエントリ群 | `profile`（世代連動）, `load_sample`（代謝）, `secret_fingerprint`（不可逆/秘匿） |
| `/events` | イベントディレクトリ | `kron_core` が記録した状態変化イベント列（`ls` / `stat` で `capacity`・`dropped` も確認可能） | `latest`, `count`, `list` |
| `/proc` | 観測ソースディレクトリ | Linux `/proc` 経由で取得する外部観測値 | `loadavg`, `meminfo` |
| `/peers` | ピアディレクトリ | 観測されたピアノードの状態群 | 各ピアのエントリ（`<peer_id>`） |
| `/tmp` | 一時領域ディレクトリ | セッション内・試行検証向けのスクラッチ項目 | 任意の一時エントリ（`touch` / `write` / `rm` で操作） |

### パス解決ルール

* `/`、`..`、`.`、およびカレントディレクトリ（`cwd`）からの相対パスを解決します。
* `cd` は上記ディレクトリ間を移動します。存在しないパスを指定した場合はエラーメッセージを標準エラーへ出力し、`cwd` を維持します。

## 3. コマンド一覧（表形式）

### 3.1 ナビゲーション・参照系

| コマンド | 構文 | 説明 |
| --- | --- | --- |
| `pwd` | `pwd` | 現在の仮想カレントディレクトリを表示します。 |
| `ls` | `ls [path]` | 指定パス（省略時は現在の `cwd`）配下のディレクトリ・エントリ一覧を表示します。 |
| `cd` | `cd [path]` | 現在の仮想ディレクトリを変更します（`..`、`.`、絶対パス、相対パスに対応。引数省略時は `/` へ移動）。 |
| `cat` | `cat <target>` | 指定した状態項目・レイヤ値・エントリ（例：`healthy`、`/state/autonomy`、`/layers/load_sample`、`/peers/peer-a`、`/tmp/note`）の内容を表示します。 |
| `stat` | `stat [path]` | 指定パスの種別、所属ディレクトリ、ロールバック／破棄／不可逆などの特性を表示します。 |
| `tree` | `tree [path]` | 指定パス（省略時は現在の `cwd`）配下の仮想ディレクトリ階層をツリー表示します。 |
| `find` | `find [path]` | 指定パス（省略時は現在の `cwd`）配下にある仮想エントリ・パスのフルパス一覧を出力します。 |

### 3.2 ファイル／値操作・シェル補助系

| コマンド | 構文 | 説明 |
| --- | --- | --- |
| `touch` | `touch <target>` | `/tmp` 配下に空の一時エントリを作成（既存時は内容を維持して更新）します。 |
| `write` | `write <target> <value...>` | 書き込み可能なエントリ（`/tmp/<name>`、`/state/healthy`（`true\|false`）、`/layers/load_sample`（`<u32>`））へ値を書き込みます。読み取り専用・不可逆項目はエラーを返します。 |
| `rm` | `rm <target>` | `/tmp` 配下の削除可能な一時エントリを削除します。保護領域はエラーを返します。 |
| `reset` | `reset [target]` | 引数省略または `all` / `/` で `load_sample` と `/tmp` を初期化します。個別対象（`load_sample` / `metabolic` / `/layers/load_sample`、`tmp` / `/tmp`、`/tmp/<name>`）の指定にも対応します。 |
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

## 4. 対話シェル（REPL）ショートカット・操作仕様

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
