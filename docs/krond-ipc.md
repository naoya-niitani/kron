# `krond` IPC 仕様（`std` 同期構成）

本ドキュメントは、`rootfs.ext4`（本丸 OS）上で常駐する `krond` デーモンと、`kron` CLI（およびホスト側ブリッジ／監視系）との間で行う Unix ドメインソケット通信の契約を定義します。ブート境界と 3 層分離は `docs/vm-architecture.md`、Rust クレート・バイナリ構成は `docs/rust-daemon-architecture.md` を参照してください。

---

## 1. 目的と責務分担

* **`krond`（常駐デーモン・真実源）**：`kron-core` の状態をメモリ上で直列化保持し、世代、健全性、負荷サンプル、自律評価、イベント履歴を一元管理します。
* **`kron` CLI（薄いクライアント）**：引数解釈と IPC 送受信のみを行い、独自状態や `vfs.rs` / `commands.rs` 系の擬似シェルロジックを保持しません。
* **ホスト側ブリッジ／Web UI**：`virtfs`（`kron_share`）や共有 I/F 経由でスナップショット取得・操作要求を中継し、可視化を行います。

---

## 2. ソケット配置とライフサイクル

### 2.1 パスと権限

* **ソケットパス**：`/run/kron/krond.sock`（`kron-ipc` のパス解決により `KRON_SOCK` で上書き可能）
* **親ディレクトリ**：`/run/kron`（`tmpfs` 上に作成、`0755`）。`rootfs.ext4` が `ro` マウントのままでもソケット作成・接続が可能です。

### 2.2 起動・終了・残留対策

1. **起動前チェック**：既存 `/run/kron/krond.sock` が存在する場合、短時間の接続テストを行います。
   * 応答あり：二重起動とみなしエラー終了（`EADDRINUSE` 相当）。
   * 接続拒否／切断：異常終了による残留ソケットとみなし `unlink` してから `bind` / `listen` します。
2. **シグナル処理**：`SIGTERM` / `SIGINT` 受信時は新規受付を停止し、進行中リクエストを完了させたうえで（任意のスナップショット保存を実行し）ソケットファイルを削除して終了します。
3. **CLI 側の接続失敗時**：`krond` 未起動やタイムアウト時は非ゼロ終了コードで返し、標準エラーへ原因（ソケットパス・未起動の旨）を出力します。暗黙のインメモリフォールバックや自動リトライは行いません。

---

## 3. ワイヤプロトコル（NDJSON）

`std::os::unix::net::UnixListener` / `UnixStream` 上で、1 接続につき 1 リクエスト・1 レスポンス（改行 `\n` 区切りの UTF-8 JSON）を基本とします。ストリーム購読（`events --follow` 等）を追加する場合は、別サブコマンドまたは明示的なモードとして拡張します。

### 3.1 リクエスト形式

```json
{
  "version": 1,
  "id": "req-0001",
  "cmd": "tick",
  "args": {
    "n": 1
  }
}
```

| フィールド | 型 | 必須 | 説明 |
| --- | --- | --- | --- |
| `version` | `u32` | 推奨 | プロトコルバージョン（現行 `1`） |
| `id` | `string` | 任意 | ログ・トレース相関用の要求 ID |
| `cmd` | `string` | 必須 | コマンド名（`status`, `tick`, `health`, `load`, `sample-load`, `sample-mem`, `peers`, `peer-update`, `peer-remove`, `autonomy`, `trial`, `commit`, `rollback`, `events`, `snapshot`） |
| `args` | `object` | 任意 | コマンド固有引数（省略時は空オブジェクト扱い） |

### 3.2 レスポンス形式（成功）

```json
{
  "version": 1,
  "id": "req-0001",
  "ok": true,
  "text": "node=kron-node healthy=true phase=Stable gen=0 profile=profile-default load=none counter=1",
  "state": {
    "node": "kron-node",
    "healthy": true,
    "phase": "Stable",
    "gen": 0,
    "profile": "profile-default",
    "load": null,
    "counter": 1
  }
}
```

### 3.3 レスポンス形式（失敗）

```json
{
  "version": 1,
  "id": "req-0001",
  "ok": false,
  "error": {
    "code": "INVALID_ARGS",
    "message": "tick expects positive integer n"
  }
}
```

| エラーコード | 意味 | CLI 終了コード目安 |
| --- | --- | --- |
| `INVALID_JSON` | 要求 JSON のパース失敗 | `2` |
| `UNSUPPORTED_VERSION` | 非対応プロトコル版 | `2` |
| `UNKNOWN_CMD` | 未定義コマンド | `2` |
| `INVALID_ARGS` | 引数型・範囲不正 | `2` |
| `STATE_CONFLICT` | `trial`/`commit`/`rollback` 等の遷移不整合 | `1` |
| `INTERNAL_ERROR` | 内部ロック・I/O 障害 | `1` |

---

## 4. 対象コマンドと互換性

`cli/src/vfs.rs` と `cli/src/commands.rs` の擬似シェル系（`pwd`, `ls`, `cd`, `cat`, `stat`, `tree`, `find`, `touch`, `write`, `rm`, `reset`, `echo`, `clear`, `history`）は IPC 対象外とし、OS 標準環境へ委譲します。

* **状態参照・遷移**：`status`, `tick`, `health`, `load`, `sample-load`, `sample-mem`, `trial`, `commit`, `rollback`, `events`
* **クラスタ**：`peers`, `peer-update`, `peer-remove`, `autonomy`
* **観測・連携**：`snapshot`（`state` と最新イベントをまとめて返す読み取り専用コマンド）

`kron` CLI は既定で `text` を表示し、`--json` 指定時はレスポンスの JSON（または `state`）をそのまま標準出力へ返します。

---

## 5. 並行性・タイムアウト・永続化

* **直列化**：`krond` 内の状態更新は単一の排他制御（`Mutex<KronState>` または専用ワーカースレッド＋`mpsc` チャネル）で直列化し、`tick 1 && status` のような連続呼び出しでも順序と状態を維持します。
* **タイムアウト**：`kron-ipc` 側の接続・読み書きタイムアウトは既定 `2000ms`（環境変数 `KRON_TIMEOUT_MS` で調整可能）。
* **永続化（段階導入）**：
  * 第 1 段階：`tmpfs` 上のメモリ保持のみで、プロセス跨ぎの共有と `events` 蓄積を検証します。
  * 第 2 段階：書き込み可能な領域（`rw` マウント、`overlayfs`、または専用 `virtio-blk` 上の `/var/lib/kron/state.json`）を確保し、一時ファイル書き込み＋`rename` によるアトミック保存・起動時復元を追加します。

---

## 6. 受け入れ基準（Phase 2 完了条件）

1. 本丸 `init` 起動後に `/run/kron/krond.sock` が作成され、再起動後も残留ソケットで起動失敗しない。
2. `kron tick 1 && kron status` で `counter=1` が維持され、`kron events` に履歴が残る。
3. `kron --json status` が有効な JSON を返し、不正コマンド時に `ok: false` と非ゼロ終了コードが返る。
