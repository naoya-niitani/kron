# Linux VM 構築手順書

WSL2（Ubuntu）ホスト側の `infra/` 配下で、任意の Linux カーネルソース（`linux-*.tar.xz`）から最小 Linux VM（`bzImage` + `initramfs.cpio.gz`）を一括構築・起動するための手順書です。共有ディレクトリは `${REPO_ROOT}/infra/qemu/share` に統一しています。

* Docker / Dev Container 側：日常的なビルド・単体テスト・アプリケーションロジックの検証、および静的リンク（`x86_64-unknown-linux-musl`）バイナリのビルド
* QEMU VM（WSL ホスト側）：Linux カーネルのブート確認、最小ユーザー空間（`initramfs`）・システム層の検証

---

## 最短セットアップと起動

### 1. カーネルアーカイブの配置

任意のカーネルソースアーカイブ（`linux-*.tar.xz`）を `infra/tarballs/` に配置します。

* *kron/infra/tarballs/linux-*.tar.xz*

### 2. 一括ビルドと `initramfs` 生成

```bash
chmod +x infra/setup.sh
./infra/setup.sh
```

`infra/tarballs/` 内の `*.tar.xz`（または第1引数で指定したアーカイブ）を自動検出・展開し、依存ツール導入、アウトオブツリーでの `bzImage` ビルド、`initramfs.cpio.gz` 生成、および `${REPO_ROOT}/infra/qemu/share` の作成までを一括で行います。

### 3. VM の起動

```bash
chmod +x infra/qemu/boot.sh
./infra/qemu/boot.sh
```

`=== kron minimal VM booted ===` とプロンプト（`~ #`）が表示されたら起動完了です。

### 4. VM の終了

* 通常終了：`Ctrl + A` を押して指を離したあと `x`
* 強制停止（別ターミナル）：`pkill -f qemu-system-x86_64`

---

## 共有フォルダ（`kron_share`）経由でのバイナリ実行

### 1. Dev Container 側で静的リンクバイナリをビルド

`CARGO_TARGET_DIR` が `/var/cache/cargo-target` に設定されているため、ターゲットを指定してビルドしたバイナリを `${REPO_ROOT}/infra/qemu/share/`（ホスト側では `<リポジトリ>/infra/qemu/share/`）へ配置します。

```bash
cargo build --target x86_64-unknown-linux-musl
cp /var/cache/cargo-target/x86_64-unknown-linux-musl/debug/cli /workspace/infra/qemu/share/cli
chmod +x /workspace/infra/qemu/share/cli
```

2. VM 内で `/mnt` にマウントして実行

```sh
mount -t 9p -o trans=virtio kron_share /mnt
/mnt/cli
```

---

## ローカル設定の上書き（任意）

`SHARE_DIR`（既定は `${REPO_ROOT}/infra/qemu/share`）やメモリ・CPU 数を環境ごとに変えたい場合のみ、`infra/qemu/env.local.sh`（`.gitignore` 対象）を作成します。

```bash
cp infra/qemu/env.local.sh.example infra/qemu/env.local.sh
```

---

## つまずいたときの確認ポイント

* `9pnet_virtio: no channels available for device kron_share`：`SHARE_DIR` のパス指定ミスやディレクトリ未作成が原因です。既定の `${REPO_ROOT}/infra/qemu/share` を使うか、`env.local.sh` のパスを確認してください。
* `/bin/sh: ...: not found`（バイナリが存在するのに実行できない場合）：動的リンカ／共有ライブラリ不足の可能性があります。`x86_64-unknown-linux-musl` などで静的リンクしたバイナリを `infra/qemu/share/` に配置してください。
* `/dev/kvm` が使えない：`kvm` グループ追加後は `newgrp kvm` または新しいシェルに入り直してください。未対応環境では `tcg` にフォールバックします。
