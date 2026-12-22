# kron ファイルシステム・ランタイム配置仕様

本ドキュメントは、本丸 OS（`rootfs.ext4`）上における Linux カーネル VFS と `kron` / `krond` の配置契約を定義します。アプリ内擬似 VFS（`cli/src/vfs.rs`）は廃止対象とし、ディレクトリ・デバイス・ソケット・永続データの境界は OS 標準のファイルシステムへ委譲します。

ブート設計は [`vm-architecture.md`](./vm-architecture.md)、IPC 契約は [`krond-ipc.md`](./krond-ipc.md)、CLI コマンドは [`command.md`](./command.md)、Rust 実装構成は [`rust-daemon-architecture.md`](./rust-daemon-architecture.md) を参照してください。

---

## 1. 基本方針

* **擬似 VFS の撤去**：`cli/src/vfs.rs` のような仮想ツリー／擬似パスは持たず、シェル操作やファイル確認は OS 標準コマンド（BusyBox / Coreutils）で行います。
* **揮発ランタイムと永続領域の分離**：ソケットや PID/実行時状態は `tmpfs` 上の `/run/kron` に置き、`rootfs.ext4` が `ro` マウントのままでも `krond` が起動できるようにします。
* **段階的な永続化**：第 1 段階は `krond` のインメモリ保持（＋イベントリング）で検証し、書き込み可能な領域（`rw`、`overlayfs`、または別 `virtio-blk`）を確保した段階でスナップショット保存を導入します。

---

## 2. 本丸 OS（`rootfs.ext4`）上の主要パス

| パス | 種別 | マウント・性質 | 用途 |
| --- | --- | --- | --- |
| `/usr/local/bin/kron` | バイナリ | `rootfs.ext4`（`0755`） | `krond` へ NDJSON を送る薄い CLI クライアント |
| `/usr/local/bin/krond` | バイナリ | `rootfs.ext4`（`0755`） | 状態を直列化保持する常駐デーモン |
| `/etc/os-release` | 設定 | `rootfs.ext4` | 本丸 OS 識別情報（`kron-rootfs`） |
| `/sbin/init` | エントリ | `rootfs.ext4`（`0755`） | 擬似 FS 初期化、`/run/kron` 作成、`krond` 起動、シェル起動 |
| `/run/kron` | ディレクトリ | `tmpfs`（`0755`） | 実行時ディレクトリ |
| `/run/kron/krond.sock` | Unix ソケット | `tmpfs` | `krond` IPC 待ち受けソケット（`KRON_SOCK` で上書き可） |
| `/proc/loadavg` | 擬似 FS | `proc` | `sample-load` の観測ソース |
| `/proc/meminfo` | 擬似 FS | `proc` | `sample-mem` の観測ソース |
| `/var/lib/kron` | ディレクトリ | `rw` / `overlayfs` / 別ディスク（任意） | 将来のアトミックな状態スナップショット保存先 |
| `/mnt/share`（例） | マウント点 | `virtfs`（`kron_share`） | ホスト側 `infra/qemu/share` との連携領域 |

---

## 3. ライフサイクルとマウント契約

### 3.1 起動時（`ro` ベースライン）

1. `initramfs` の `/init` が `/dev/vda`（`rootfs.ext4`）を `/newroot` へマウントし、`switch_root` で本丸へ移譲します。
2. 本丸の `/sbin/init`（または起動スクリプト）が `/proc`、`/sys`、`/dev`、`/run` を整備します。
3. `/run/kron` を作成し、残留ソケットを検査・回収したうえで `krond` をバックグラウンド起動します。

### 3.2 残留ソケットと二重起動の扱い

* `/run/kron/krond.sock` が残っている場合、`krond` は短時間接続を試みます。
* 応答があれば二重起動としてエラー終了し、接続拒否／切断なら残留ソケットを `unlink` してから `bind` します。

### 3.3 永続スナップショット（第 2 段階・任意）

* `ro` マウントのままでは `/var/lib/kron` への書き込みは行いません。
* 永続化を有効にする場合は、一時ファイルへの書き込み後に `rename`（アトミック更新）を行い、起動時に復元します。

---

## 4. `kron-core` 内のデータ境界（パス非依存）

ドメイン状態（世代、健全性、負荷サンプル、ピア鮮度、自律評価、イベント列）はファイルパスを持たず、`kron-core` の構造体および `snapshot` JSON として扱います。UI や監視系が参照する際も仮想パスではなく IPC 応答を基準とします。
