# Linux VM 構築手順書

## 1. 目的と役割分担

WSL2（Ubuntu）ホスト側の `~/dev/kron/infra` 配下で、QEMU（`qemu-system-x86_64`）を用いた最小 Linux VM（`bzImage` + `initramfs.cpio.gz`）を構築・起動するための手順書です。Dev Container 側に余計なマウントを増やさず、ホスト側で完結させます。

* **Docker / Dev Container 側**：日常的なビルド・単体テスト・アプリケーションロジックの検証を担当します。
* **QEMU VM（WSL ホスト側）**：`linux-7.3.9` カーネルの起動確認、最小ユーザー空間（`initramfs`）での動作検証、ホストカーネルから切り離したシステム層の挙動確認を担当します。

---

## 2. アーカイブ配置と一括構築（`setup.sh`）

1. カーネルソースアーカイブ（`linux-7.3.9.tar.xz`）を `~/dev/kron/infra/tarballs/` に配置します。

```bash
mv /mnt/c/Users/<ユーザー名>/Downloads/linux-7.3.9.tar.xz ~/dev/kron/infra/tarballs/
```

2. `~/dev/kron/infra/setup.sh` を実行すると、以下を一括で行います。

* `qemu-system-x86_64` の導入確認と、`/dev/kvm` 存在時の `kvm` グループ追加案内・権限確認
* カーネルビルドおよび `initramfs.cpio.gz` 作成に必要なパッケージ（`build-essential`, `flex`, `bison`, `bc`, `libssl-dev`, `libelf-dev`, `libncurses-dev`, `busybox-static`, `cpio`, `gzip`）の導入
* `~/dev/kron/infra/kernel/linux-7.3.9` への展開と、`~/dev/kron/infra/kernel/out` への `bzImage` ビルドおよび `artifacts/bzImage` へのコピー
* 静的リンク版 BusyBox（`/bin/busybox`、`/bin/sh`、`/bin/mount` 等）と `/init`（`/proc`, `/sys`, `/dev` マウント後に `/bin/sh` 起動）を含む `artifacts/initramfs.cpio.gz` の生成

```bash
chmod +x ~/dev/kron/infra/setup.sh
~/dev/kron/infra/setup.sh
```

---

## 3. VM の起動確認と終了方法

`env.local.sh` は必須ではありません。必要な場合のみローカル環境変数（`MEMORY_MB`、`SMP_CPUS` など）を上書きする用途で使います。

1. 起動テストを実行します。

```bash
unset KERNEL_IMG
~/dev/kron/infra/qemu/boot.sh
```

2. シリアルコンソール（`ttyS0`）に `=== kron minimal VM booted ===` とシェルプロンプト（`~ #`）が表示されることを確認します。
3. シェル内で `/proc`・`/sys`・`/dev` のマウント状態を確認します。

```sh
cat /proc/mounts
ls /proc /dev /mnt
```

4. QEMU を終了したいときは **`Ctrl + A` を押して指を離したあと `x`** を押します。抜けない場合は、別ターミナルから `pkill -f qemu-system-x86_64` で停止します。

---

## 4. よくあるつまずきと対処

* **`Kernel image not found: ...`**：`KERNEL_IMG` 環境変数や `env.local.sh` に存在しないパスが残っています。`unset KERNEL_IMG` を実行するか、実際の `bzImage` パスを指定してください。
* **`mount: not found`**：`initramfs` 内に `mount` へのリンクがない場合に発生します。`setup.sh` 側で `/bin/mount` リンクを作成して `initramfs.cpio.gz` を再生成してください。
* **`No working init found`**：`initramfs.cpio.gz` 内の `/init` や `/bin/sh` が欠けているか、`/init` に実行権限（`chmod +x`）がありません。
* **`TSC found unstable ... Switched to clocksource hpet`**：ブート直後に TSC のズレを検知して `hpet` へ切り替えた通常の情報ログです。
