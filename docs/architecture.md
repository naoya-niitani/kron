# kron アーキテクチャとモジュール構成

本ドキュメントは、`kron` の全体アーキテクチャと Rust モジュール境界を定義します。ブート設計は [`vm-architecture.md`](./vm-architecture.md)、IPC 契約は [`krond-ipc.md`](./krond-ipc.md)、Rust デーモン実装方針は [`rust-daemon-architecture.md`](./rust-daemon-architecture.md)、コマンド仕様は [`command.md`](./command.md)、ファイルシステム・ランタイム配置は [`filesystem.md`](./filesystem.md) を参照してください。

## 1. 設計の基本原則

* **真実源の一元化**：ノード状態、世代遷移、3 層データ境界、単調増加カウンタ、イベント履歴、ピア鮮度、自律評価は本丸 OS（`rootfs.ext4`）上の常駐デーモン `krond` が直列化保持します。
* **薄いクライアント**：`kron` CLI はインメモリ状態や擬似 VFS を持たず、Unix ドメインソケット（既定 `/run/kron/krond.sock`）経由で NDJSON リクエストを送信し、テキストまたは JSON を出力します。
* **OS 標準環境への委譲**：`cli/src/vfs.rs` と `cli/src/commands.rs` の擬似シェル系は廃止対象とし、シェル操作やファイル確認は BusyBox / Coreutils などの OS 標準ツールへ委譲します。
* **`std` 同期ベースの軽量性**：最小 `rootfs.ext4`（`musl` ビルド想定）への同梱を見据え、非同期ランタイムを避けて `std::os::unix::net::UnixListener` と `std::sync` で構成します。
* **依存の一方向性**：`kron-core`（最下層）→ `kron-ipc`（ワイヤ契約）→ `krond` / `kron`（バイナリ層）の順で参照し、循環依存を防ぎます。

## 2. 3 層システム境界

```mermaid
flowchart LR
    subgraph Host["ホスト側"]
        UI["Web UI / ブリッジ"]
    end

    subgraph VM["QEMU VM（rootfs.ext4 本丸）"]
        Init["/sbin/init"]
        Krond["krond（常駐デーモン・Single Writer）"]
        Core["kron-core（状態機械・不変条件）"]
        Kron["kron CLI（薄いクライアント）"]
        Sock["/run/kron/krond.sock (tmpfs)"]

        Init --> Krond
        Krond --> Core
        Krond --- Sock
        Kron -->|NDJSON| Sock
    end

    UI <-->|virtfs / 操作口| VM
```

## 3. モジュール・バイナリ構成

### 3.1 `core/`（`kron-core` ライブラリ）

| ファイル | 主な責務 |
| --- | --- |
| `core/src/lib.rs` | 公開 API、`NodeCore` 本体、状態遷移・イベント記録・スナップショット生成 |
| `core/src/types.rs` | `GenerationPhase`、`NodeStatus`、`CoreEventKind`、`EventRecord` 等の基本型 |
| `core/src/boundary.rs` | 世代連動・代謝・秘匿／不可逆の 3 層データ境界と不変条件 |
| `core/src/peers.rs` | ピア観測、鮮度（`staleness` / `is_stale`）、集約、最小負荷健全ピア選定 |
| `core/src/autonomy.rs` | `AutonomyPolicy` と決定論的な自律評価・遷移 |

### 3.2 `ipc/`（`kron-ipc` ライブラリ・計画）

| ファイル | 主な責務 |
| --- | --- |
| `ipc/src/lib.rs` | NDJSON リクエスト／レスポンス型、エラーコード、送受信ヘルパ |
| `ipc/src/path.rs` | ソケットパス解決（`KRON_SOCK`、既定 `/run/kron/krond.sock`）とタイムアウト設定 |

### 3.3 `cli/`（バイナリ群・移行対象）

| パス | 状態 | 主な責務 |
| --- | --- | --- |
| `cli/src/bin/krond.rs`（計画） | 追加 | `UnixListener` 待ち受け、直列実行、残留ソケット回収、シグナル後始末 |
| `cli/src/bin/kron.rs`（計画） | 追加 | 引数パース、IPC 送信、テキスト／`--json` 出力 |
| `cli/src/telemetry.rs` | 維持／移管 | `/proc/loadavg`、`/proc/meminfo` の観測と正規化 |
| `cli/src/tty.rs` | 維持（任意） | ローカル TTY 補助（非 IPC 経路） |
| `cli/src/vfs.rs` | **廃止対象** | 擬似 VFS。OS 標準環境へ委譲後に削除 |
| `cli/src/commands.rs` | **廃止対象** | 過渡期ディスパッチャ。`kron-ipc` / `kron.rs` へ移行後に削除 |
| `cli/src/tui.rs` | **廃止／退避対象** | 罫線 TUI。ホスト側 Web UI へ移行 |

## 4. テストと検証の階層

* **ユニットテスト（`core` / `ipc`）**：状態遷移、不変条件、NDJSON パース、エラーコード変換を `cargo test` で検証します。
* **ホスト結合テスト**：一時ディレクトリ上の Unix ソケットで `krond` を起動し、連続コマンド・`SIGTERM`・残留ソケット回収を確認します。
* **VM 結合テスト**：`switch_root` 後の本丸で `krond` 常駐を確認し、`kron tick 1 && kron status` と `kron --json status` を検証します。

## 5. 将来拡張の境界

* **永続スナップショット**：`rw` / `overlayfs` / 別 `virtio-blk` 領域を確保した段階で、一時ファイル＋`rename` によるアトミック保存を `krond` へ追加します。
* **台帳・分散通信・隔離ワーカー**：単一ノードの `krond`＋`kron` 安定後に、追記型台帳、ピア同期トランスポート、重量級推論ワーカーを別モジュール／クレートとして接続します。
