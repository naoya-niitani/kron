# kron VM 構成とブート設計

`kron` の VM 構築は、**ブート入口（`initramfs`）**、**実 OS 環境（`rootfs.ext4`）**、**体験・可視化層（ホスト側 Web UI）** を分離する構成を採ります。`initramfs` から `rootfs.ext4` へ `switch_root` するブート境界は確立済みであり、本丸 OS 側では常駐デーモン（`krond`）と Unix ドメインソケットによって状態を保持します。その後に過渡期の CLI 部品（`vfs.rs` / `commands.rs`）の廃止と Web UI 連携へ進めます。

---

## 1. 目的と全体像

これまでの試行で、単一のバイナリや TUI の中に「仮想ファイルシステム」「汎用シェルコマンド」「ダッシュボード描画」を詰め込むと、以下の課題が顕在化しました。

| 課題領域 | 従来の問題 | 切り離し後の狙い |
| --- | --- | --- |
| **視覚的体験** | 罫線ベースの TUI では状態遷移や負荷、ピア鮮度の手応えが伝わりにくい | ホスト側 Web UI でカード・グラフ・イベントログを提示する |
| **責務の境界** | CLI 側に擬似パスや `ls` / `cat` を抱え、OS 側の標準ツールと二重管理になる | 汎用操作は OS 側へ委譲し、CLI／コアは `kron` 固有操作と出力に集中する |
| **状態の一貫性** | 単発 CLI 実行ごとにインメモリ状態が初期化され、プロセス跨ぎで保持できない | 本丸の `krond` 常駐デーモンが真実源となり、CLI は薄いクライアントとして通信する |
| **切り分け性** | ブート基盤・OS 本体・UI の変更が絡み、どこで止まったか追いにくい | 起動境界（`switch_root`）とモジュール化スクリプトで段階的に検証する |

```mermaid
flowchart LR
    subgraph Host["ホスト側"]
        UI["Web UI（デスクトップ風）"]
        Bridge["ブリッジ / ポーリング・操作口"]
        UI <--> Bridge
    end

    subgraph VM["QEMU VM"]
        direction TB
        subgraph InitRD["initramfs（入口・使い捨て）"]
            I1["擬似FSマウント（proc/sys/dev）"]
            I2["switch_root"]
            I1 --> I2
        end

        subgraph RootFS["rootfs.ext4（本丸 OS）"]
            R1["/sbin/init・標準コマンド群"]
            R2["krond（Unix ソケット常駐）"]
            R3["kron CLI（薄いクライアント）"]
            R1 --> R2
            R3 -->|NDJSON| R2
        end

        I2 -->|PID 1 移譲| R1
        R2 -.->|JSON スナップショット / 操作| Bridge
    end

```

---

## 2. 全体構成（3 層分離）

| レイヤ | 配置・接続先 | 役割 | 主な中身 |
| --- | --- | --- | --- |
| **`initramfs`** | QEMU `-initrd` | ブート入口・切り替え役 | BusyBox（最小）＋ `/init`（`virtio-blk` 待機・`mount`・`switch_root`） |
| **`rootfs.ext4`** | QEMU `virtio-blk-pci`（`/dev/vda`） | 実 OS 環境（本丸） | `/etc/os-release`、BusyBox/標準コマンド群、`krond`、`kron` |
| **ホスト側 Web UI** | ホスト PC（`virtfs` / ブリッジ連携） | 可視化・操作の体験層 | JSON スナップショット表示、グラフ、`trial` / `commit` 等 |

---

## 3. `infra/qemu/` スクリプト構成

`setup.sh` は責務ごとに分割し、再生成コストと切り分け単位を揃えます。

| ファイル | 役割 | 主な実行タイミング |
| --- | --- | --- |
| `infra/qemu/lib/common.sh` | 共通パス・ディレクトリ初期化 | 各スクリプトから `source` |
| `infra/qemu/prepare-host.sh` | QEMU / `/dev/kvm` 確認とビルド依存導入 | 初回セットアップ時 |
| `infra/qemu/build-kernel.sh` | カーネルソース展開・`defconfig`・`bzImage` 生成 | カーネル変更時 |
| `infra/qemu/build-initramfs.sh` | `switch_root` 対応 `/init` と `initramfs.cpio.gz` 生成 | `initramfs` 修正時 |
| `infra/qemu/build-rootfs.sh` | 最小 `rootfs.ext4`（`/etc/os-release`・BusyBox・`kron` / `krond`）生成 | 本丸イメージ更新時 |
| `infra/qemu/setup.sh` | ホスト準備・カーネル・`initramfs` を順に呼ぶ薄い入口 | 一括構築時 |
| `infra/qemu/boot.sh` | `bzImage`・`initramfs.cpio.gz`・`rootfs.ext4`・`virtfs` を束ねて起動 | 毎回の起動・検証時 |

---

## 4. 起動順序と状態の見分け方

```mermaid
sequenceDiagram
    autonumber
    participant Q as QEMU
    participant K as カーネル
    participant I as initramfs (/init)
    participant D as virtio-blk (rootfs.ext4)
    participant S as krond (/run/kron/krond.sock)
    participant C as kron CLI / シェル

    Q->>K: bzImage, initrd, vda, virtfs 起動
    K->>I: 擬似FS (proc/sys/dev) マウント
    I->>D: /dev/vda 出現待ち → /newroot へ mount
    I->>C: mount --move 後に exec switch_root
    C->>S: 本丸 init から krond 常駐起動・ソケット bind
    C->>S: kron コマンド送信 → 状態遷移・応答

```

| 観測される状態 | 判定 | 主な意味 |
| --- | --- | --- |
| 最小シェル（`ash`）で `/etc/os-release` が無い・`WARN: init not found` | `initramfs` 滞留 / 未移譲 | 実 `rootfs` 未到達、または本丸側 `/bin/sh`・`init` 不足 |
| `/etc/os-release` が `kron-rootfs` で `/usr/local/bin/kron` が応答 | `switch_root` 成功 | 本丸 OS 環境へ移行完了（Phase 1 完了） |
| `tick 1 && status` で `counter=0` に戻る | 状態非共有（過渡期） | `krond` 未導入／単発インメモリ実行のまま |
| `vfs.rs` / `commands.rs` の擬似パスに依存している | 過渡期 | 本丸確立後に外す対象が残っている状態 |

---

## 5. ファイルシステムと状態保持の考え方

### カーネル VFS と `kron` の関係

* **Linux カーネルの VFS**：`ext4`、`tmpfs`、`virtfs` などを統一的に扱うカーネル側の抽象層。
* **アプリ側の `vfs.rs`**：カーネル VFS の代替にはならず、CLI 内部に独自ツリーを抱えると OS 側の実体や外部 UI との整合性が崩れやすい。

| 責務の置き場 | 扱うもの | 方針 |
| --- | --- | --- |
| **常駐デーモン（`krond`）** | 世代、健全性、負荷、ピア鮮度、自律評価、イベント列 | `/run/kron/krond.sock` 経由で直列化保持（詳細は `docs/krond-ipc.md`） |
| **CLI クライアント（`kron`）** | 引数解釈、ソケット送受信、テキスト／JSON 表示 | 状態を持たない薄いクライアントへ寄せる |
| **OS 標準領域（`rootfs` / `tmpfs`）** | ソケット配置（`/run/kron`）、設定、任意のスナップショット保存 | OS 側のディレクトリ・ツール群へ委譲 |

---

## 6. ブート契約と前提条件

`initramfs` から `rootfs.ext4` へ `switch_root` する際、双方が暗黙に前提とする契約を以下に固定する。

| 項目 | 契約・前提 | 備考 |
| --- | --- | --- |
| **`console=`** | `ttyS0`（`nokaslr` 併用可） | シリアルログとシェル到達の確認に使用 |
| **`root=`** | `/dev/vda` | `virtio-blk-pci` で接続する `rootfs.ext4` |
| **`ro` / `rw`** | 初期検証は `ro`、ソケットは `/run/kron`（`tmpfs`） | 永続スナップショット保存時は `rw` または `overlayfs` / 別ディスクを明示 |
| **`init=`** | 切り分け中は `/bin/sh`、常駐デーモン起動後は `/sbin/init` | `boot.sh` の `INIT_BIN` で上書き |
| **`kron` / `krond`** | `/usr/local/bin/`（権限 `0755`）、静的リンク優先 | `musl` ビルド等で共有ライブラリ差異を回避 |
| **共有領域** | `virtfs`（`mount_tag=kron_share`） | ホスト側 `infra/qemu/share` との連携用 |

---

## 7. 失敗モードと切り分け

症状が出たときは、**カーネル／デバイス → `initramfs` → `switch_root` → `rootfs` → `krond` IPC** の順で切り分ける。

| 症状・ログの兆候 | 疑うべきレイヤ | 最初の確認ポイント |
| --- | --- | --- |
| `root=` デバイスが見つからない・タイムアウトする | QEMU / カーネル | `virtio-blk-pci` アタッチ有無、ドライバ組み込み、`/dev/vda` 一致 |
| `switch_root` に進まず `ash` に落ちる | `initramfs` | `initramfs.cpio.gz` 再生成有無、`/init` の `switch_root` 実装 |
| `WARN: init not found in rootfs` | `rootfs.ext4` | `/bin/sh`（BusyBox）や `INIT_BIN` の実在・実行権限 |
| `kron` 実行後に `counter=0` へ戻る | `krond` / IPC | `krond` 起動有無、`/run/kron/krond.sock` 接続先 |
| `kron` が起動しない・即終了する | バイナリ | 権限 `0755`、アーキテクチャ（`x86_64`）、静的リンク整合 |

---

## 8. `vfs.rs` / `commands.rs` の廃止条件と退避先

`vfs.rs` と `commands.rs` は本丸 OS 環境へ移行するまでの過渡期部品とし、**`krond` 経由の疎通確認後**に段階的に廃止する。

### 廃止を実行してよい条件（すべて満たすこと）

1. `switch_root` 後の `rootfs.ext4` 環境で `krond` が常駐し、`kron` から `status` / `tick` / `load` / `peers` / `events` の状態遷移がプロセス跨ぎで維持される。
2. `kron` 固有操作（`trial` / `commit` / `rollback` / `autonomy` 等）と JSON スナップショット出力の呼び出し口が、2 ファイル外へ退避済みである。
3. 2 ファイルを削除した状態でビルドおよびコア系テストが通過する。

### 退避先と残すもの

| 対象 | 扱い | 退避先・方針 |
| --- | --- | --- |
| **固有操作・スナップショット出力** | 残す・移す | コア状態管理と `krond` ハンドラ／IPC 層へ集約 |
| **UI 側の状態参照** | 整理 | 仮想パスや汎用コマンドの戻り値ではなく、スナップショット／IPC 応答を参照 |
| **`vfs.rs` / `commands.rs`** | 廃止 | `krond` 疎通と退避を確認した後に削除し、擬似シェル依存を解消 |

---

## 9. 推進フェーズと未決事項

| フェーズ | ゴール | 状態 |
| --- | --- | --- |
| **Phase 1: ブート境界の確立** | `initramfs` → `switch_root` → `rootfs.ext4` で `kron` 起動 | **完了** |
| **Phase 2: `krond` 常駐化と CLI の純化** | Unix ソケット状態保持、`vfs.rs` / `commands.rs` 廃止、JSON 出力 | **次着手** |
| **Phase 3: ホスト側 Web UI 接続** | スナップショット表示 → `trial` / `commit` / `rollback` / `autonomy` 配線 | Phase 2 並行〜後続 |
| **Phase 4: ベース OS 方針確定** | 標準コマンド群とパッケージ運用、任意のスナップショット永続化確定 | 保留・土台固め後 |

* **関連ドキュメント**：`docs/krond-ipc.md`（`krond` のソケット契約・NDJSON 仕様）、`docs/ui-layout.md`（ホスト側 Web UI のレイアウト設計）。
