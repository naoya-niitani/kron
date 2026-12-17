# Linux VM 構築手順書

WSL2（Ubuntu）ホスト側の `~/dev/kron/infra` 配下で、任意の Linux カーネルソース（`linux-*.tar.xz`）から最小 Linux VM（`bzImage` + `initramfs.cpio.gz`）を一括構築・起動するための手順書です。Dev Container 側に余計なマウントを増やさず、ホスト側で完結させます。

* **Docker / Dev Container 側**：日常的なビルド・単体テスト・アプリケーションロジックの検証
* **QEMU VM（WSL ホスト側）**：Linux カーネルのブート確認、最小ユーザー空間（`initramfs`）・システム層の検証

---

## 最短セットアップと起動

### 1. カーネルアーカイブの配置

任意のカーネルソースアーカイブ（`linux-*.tar.xz`）を `~/dev/kron/infra/tarballs/` に置きます（初回実行でディレクトリが自動作成されるため、先に `setup.sh` を一度呼んでから配置しても構いません）。

* *kron/infra/tarballs/linux-*.tar.xz*

### 2. 一括ビルドと `initramfs` 生成

```bash
chmod +x ~/dev/kron/infra/setup.sh
~/dev/kron/infra/setup.sh
```

`infra/tarballs/` 内の `*.tar.xz`（または第1引数で指定したアーカイブ）を自動検出・展開し、QEMU / `/dev/kvm` 確認、依存パッケージ導入、アウトオブツリーでの `bzImage` ビルド、および BusyBox と `/init` を含む `initramfs.cpio.gz` 生成までを一括で行います。

### 3. VM の起動と動作確認

```bash
chmod +x ~/dev/kron/infra/qemu/boot.sh
~/dev/kron/infra/qemu/boot.sh
```

シリアルコンソールに `=== kron minimal VM booted ===` とシェルプロンプト（`~ #`）が表示されたら起動完了です。必要ならシェル内でマウント状態を確認します。

```sh
cat /proc/mounts
```

### 4. VM の終了方法

* **通常終了**：`Ctrl + A` を押して指を離したあと `x`
* **強制停止（別ターミナル）**：`pkill -f qemu-system-x86_64`

---

## ローカル設定の上書き（任意）

メモリ割り当て（`MEMORY_MB`）、CPU 数（`SMP_CPUS`）、共有ディレクトリ（`SHARE_DIR`）などをローカル環境向けに上書きしたい場合のみ、`env.local.sh.example` をコピーして `~/dev/kron/infra/qemu/env.local.sh`（`.gitignore` 対象）を作成します。通常は不要です。

```bash
cp ~/dev/kron/infra/qemu/env.local.sh.example ~/dev/kron/infra/qemu/env.local.sh
```

---

## つまずいたときの確認ポイント

* **`No .tar.xz kernel archive found`**：`~/dev/kron/infra/tarballs/` に `*.tar.xz` が置かれていません。アーカイブを配置するか、パスを引数に渡して `setup.sh` を実行してください。
* **`Kernel image not found`**：`~/dev/kron/infra/setup.sh` が未完了か、`KERNEL_IMG` に存在しないパスが指定されています（`unset KERNEL_IMG` を試してください）。
* **`/dev/kvm` が使えない**：`kvm` グループ追加後は `newgrp kvm` または新しいシェルに入り直してください。未対応環境では `tcg` にフォールバックします。
* **`TSC found unstable ... Switched to clocksource hpet`**：クロックソース切り替えの通常の情報ログです（エラーではありません）。
