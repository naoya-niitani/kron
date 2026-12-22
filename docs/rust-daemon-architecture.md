# Rust デーモン・CLI アーキテクチャ（`std` 同期構成）

本ドキュメントは、本丸 OS（`rootfs.ext4`）上で状態を保持する `krond` 常駐デーモンと、そのクライアントである `kron` CLI の Rust 実装方針を定義します。ブート境界は `docs/vm-architecture.md`、ワイヤプロトコルは `docs/krond-ipc.md` を参照してください。

## 1. 設計方針（なぜ `std` 同期か）

* **依存とバイナリサイズの抑制**：最小 `rootfs.ext4`（`musl` ビルド想定）へ同梱する前提のため、非同期ランタイム（`tokio` 等）を避け、`std::os::unix::net::UnixListener` と `std::sync` による同期実装を採用します。
* **真実源の一元化**：状態遷移は `krond` 側で直列化し、`kron` CLI はインメモリ状態を一切保持しません。
* **過渡期コードの段階的撤去**：`cli/src/vfs.rs` と `cli/src/commands.rs`（および TUI 依存）は、コア状態と IPC 契約の安定後に廃止します。

## 2. クレート・モジュール構成

既存の `core/` と `cli/` を土台にしつつ、IPC 契約とバイナリ境界を明確化します。

```text
workspace/
├── core/                      # kron-core（ライブラリ）
│   └── src/
│       ├── lib.rs             # KronState / 状態遷移 / イベント記録
│       ├── boundary.rs        # 世代・境界・trial/commit/rollback
│       ├── peers.rs           # ピア鮮度・クラスタ管理
│       ├── autonomy.rs        # 自律評価ロジック
│       └── types.rs           # ドメイン型・スナップショット型
├── ipc/                       # kron-ipc（ライブラリ）
│   └── src/
│       ├── lib.rs             # NDJSON リクエスト/レスポンス型・I/O ヘルパ
│       └── path.rs            # ソケットパス解決（既定: /run/kron/krond.sock）
└── cli/                       # バイナリ群（または krond / kron 分離）
    └── src/
        ├── bin/
        │   ├── krond.rs       # 常駐デーモン（Unix ソケット待ち受け）
        │   └── kron.rs        # 薄い CLI クライアント（テキスト / --json）
        ├── telemetry.rs       # 負荷・メモリ採取（必要に応じ core/krond へ移管）
        └── tty.rs             # 対話 TTY 補助（ローカル利用時のみ）
```

※ まずは `cli/Cargo.toml` の `[[bin]]` ターゲット（`krond` / `kron`）として切り出し、依存が落ち着いた段階で Cargo workspace 化しても構いません。

## 3. 各コンポーネントの責務

### 3.1 `kron-core`
* パス・ソケット・標準入出力を知らない純粋なドメイン層。
* `apply_command(cmd)` のように単一スレッド／ロック下から呼べる状態遷移 API を提供します。
* `snapshot()` で外部公開用の状態・最新イベントを返します。

### 3.2 `kron-ipc`
* `docs/krond-ipc.md` に準拠したリクエスト／レスポンスの型定義と `serde`（または手書き軽量パーサ）による NDJSON 送受信。
* `KRON_SOCK`（既定 `/run/kron/krond.sock`）および `KRON_TIMEOUT_MS`（既定 `2000`）の解決。

### 3.3 `krond`（常駐デーモン）
* **起動とソケット残留対策**：`/run/kron/krond.sock` が既存なら短時間接続を試み、死んでいれば `unlink` してから `bind` します。二重起動はエラー終了します。
* **直列化（Single Writer）**：`Mutex<KronState>` または専用ワーカースレッド＋ `mpsc` チャネルでコマンドを逐次実行します。`tick 1 && status` のような連続呼び出しでも順序と状態が崩れません。
* **接続ハンドラ**：接続ごとに 1 行（NDJSON）を読み、応答を返して閉じます。不正 JSON や切断でデーモン全体が落ちないようエラーを隔離します。
* **シグナル処理**：`SIGTERM` / `SIGINT` 受信時に受付を停止し、ソケットを削除して終了します。任意のスナップショット保存を有効にしている場合はアトミック書き込み（一時ファイル＋`rename`）を行います。

### 3.4 `kron`（CLI クライアント）
* 引数（`status`, `tick`, `load`, `peers`, `events`, `trial`, `commit`, `rollback`, `autonomy`, `snapshot` 等）を IPC リクエストへ変換して送信します。
* 既定は `text`、 `--json` 指定時は JSON を標準出力へ出します。
* 未起動・タイムアウト時は非ゼロ終了コードと原因を標準エラーへ返し、暗黙のインメモリフォールバックは行いません。

## 4. `vfs.rs` / `commands.rs` の撤去手順

1. `core` に状態遷移・イベント・スナップショット生成を集約し、単体テストを通す。
2. `ipc` に NDJSON 契約を実装し、`krond` と `kron` の疎通（`tick 1 && status` で `counter=1` 維持）を確認する。
3. `cli/src/commands.rs` と `cli/src/vfs.rs` の参照を `kron.rs` / `krond.rs` から外し、削除する。
4. `infra/qemu/build-rootfs.sh` に `krond` と `kron` を同梱し、本丸 `init` からの常駐起動を検証する。

## 5. テスト・検証方針

* **ユニットテスト**：`core` の状態遷移、`ipc` の NDJSON パース／エラーコード変換。
* **結合テスト（ホスト）**：一時ディレクトリ上の Unix ソケットを用いた `krond` 起動 → 複数 `kron` 呼び出し → `SIGTERM` 後の再起動・残留ソケット回収。
* **VM 結合テスト**：`switch_root` 後の本丸で `krond` 稼働を確認し、`kron tick 1 && kron status` と `kron --json status` を検証。
