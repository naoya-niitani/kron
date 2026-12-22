# インフラ構想・QEMU VM／コンテナ計画

> **目的：** `kron` において、高速なローカル／コンテナ開発と、QEMU/KVM による最小 Linux VM（`initramfs` → `switch_root` → `rootfs.ext4`）でのブート・デーモン検証をどう切り分けるかを整理し、反復を止めずに進めるための基盤方針を定めます。ブート設計は [`vm-architecture.md`](./vm-architecture.md)、IPC 契約は [`krond-ipc.md`](./krond-ipc.md)、Rust 構成は [`rust-daemon-architecture.md`](./rust-daemon-architecture.md) を参照してください。

## 1. 位置づけと役割分担

* **高速な開発ループ（ホスト／Docker コンテナ）：** `kron-core` の純粋な状態遷移・不変条件、`kron-ipc` の NDJSON 契約、`krond` / `kron` の単体・結合テストを `cargo test` / `cargo clippy` で素早く検証します。
* **ブート・デーモン検証（QEMU/KVM 最小 VM）：** `initramfs` から `rootfs.ext4`（`/dev/vda`）へ `switch_root` し、本丸側で `krond` 常駐デーモンと `kron` クライアントがプロセス跨ぎで状態を維持できるかを確かめます。
* **分散・障害実験（後続）：** 単一 VM の `krond`＋`kron` 土台が固まったあと、ピア観測・自律評価・ネットワーク遅延や切断を検証します。

## 2. コンテナ（`Docker`）のベースラインと VM との関係

* 既存のコンテナ環境（`infra/docker/node` や Dev Container 等）は、ビルド・静的解析・テストのベースラインとして維持します。
* VM 起動やカーネル再ビルドの待ち時間を避けるため、まずはホスト／コンテナ側で `kron`・`krond` のビルドとテストを通し、成果物を `infra/qemu/build-rootfs.sh` へ取り込みます。

## 3. `infra/qemu/` スクリプト構成と運用

`setup.sh` は責務ごとに分割し、再生成コストと切り分け単位を揃えています。

```text
infra/
├── docker/                     # コンテナ／Dev Container 開発・テスト環境
└── qemu/
    ├── lib/common.sh           # 共通パス・ディレクトリ初期化
    ├── prepare-host.sh         # QEMU / KVM / ビルド依存の確認・導入
    ├── build-kernel.sh         # カーネルビルド（bzImage 生成）
    ├── build-initramfs.sh      # switch_root 対応 /init と initramfs.cpio.gz 生成
    ├── build-rootfs.sh         # rootfs.ext4 生成（BusyBox・/etc/os-release・krond/kron）
    ├── setup.sh                # ホスト準備・カーネル・initramfs を順に呼ぶ入口
    ├── boot.sh                 # bzImage / initramfs / vda(rootfs.ext4) / virtfs 起動
    ├── env.local.sh[.example]  # ローカル環境変数オーバーライド
    ├── share/                  # virtfs (kron_share) 共有ディレクトリ
    └── artifacts/              # 生成物（bzImage, initramfs.cpio.gz, rootfs.ext4）
```

### よく使う実行手順

1. **初回／カーネル・`initramfs` 構築**：`./infra/qemu/setup.sh`（所有権・権限が `root` になった場合は `chown` / `chmod +x` で整備）。
2. **`rootfs.ext4` の再生成（カーネル再ビルド不要）**：`./infra/qemu/build-rootfs.sh` で BusyBox（`sh` 等）と `/usr/local/bin/kron`・`/usr/local/bin/krond` を同梱します。
3. **VM 起動と切り分け**：
   * シェル／ブート切り分け：`INIT_BIN=/bin/sh ./infra/qemu/boot.sh`
   * 本丸常駐起動（`krond` 起動後）：`INIT_BIN=/sbin/init ./infra/qemu/boot.sh`

## 4. `rootfs.ext4` へのバイナリ同梱と注意点

* `rootfs.ext4` には `/bin/sh`（BusyBox）および `/usr/local/bin/kron`・`/usr/local/bin/krond`（権限 `0755`）を配置します。
* `kron` / `krond` は共有ライブラリ差異を避けるため静的リンク（`musl` 等）を優先します。
* `boot.sh` は初期検証で `rootfs.ext4` を `ro` 扱いとする前提のため、ソケットは `tmpfs` 上の `/run/kron/krond.sock` に配置します。将来のスナップショット永続化（`/var/lib/kron/state.json`）は `rw` / `overlayfs` / 別ディスク導入時に有効化します。

## 5. 段階導入のガードレール

* **Phase 1（完了）：** `initramfs` → `switch_root` → `rootfs.ext4` で `/etc/os-release` と `/usr/local/bin/kron` の起動を確認済み。
* **Phase 2（進行中）：** `krond` 常駐化と `kron` の薄いクライアント化、`vfs.rs` / `commands.rs` 撤去、JSON 出力対応。
* **Phase 3（後続）：** `virtfs`（`kron_share`）やブリッジを介したホスト側 Web UI 接続。
