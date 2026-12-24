# インフラ・VM 検証基盤ガイド

`kron` におけるビルド・テスト環境と、QEMU/KVM 最小 VM によるブート・常駐デーモン検証の境界および運用導線をまとめます
コア状態・世代遷移・IPC 契約などの概念正本は `docs/` 配下の各仕様書を参照してください

## 1. 役割分担と境界

* **ビルド・単体検証（コンテナ／ホスト）**：`kron-core` の状態遷移・不変条件、`kron-ipc` の NDJSON 契約、`krond` / `kron` のテストを高速に回します
* **隔離ブート・常駐検証（QEMU/KVM 最小 VM）**：`initramfs` から `rootfs.ext4` へ移譲し、本丸側で `krond` 常駐と `kron` からの状態維持を検証します
* **非共有の原則**：作業ディレクトリや生成物の所有権ズレを避けるため、ビルド側と VM 側の境界を分け、必要に応じて所有権を回収します

## 2. スクリプト構成と外部化ファイル

* `infra/qemu/setup.sh`：ホスト準備、カーネルビルド、`initramfs` 生成を順に実行する非対話ビルド入口
* `infra/qemu/run-vm.sh`：`setup.sh` の流れを踏襲しつつ、任意での `rootfs.ext4` 生成、成果物・作業領域の所有権回収、`boot.sh` 起動をまとめた常設導線（`--with-rootfs` / `--no-boot` / `--no-chown`）
* `infra/qemu/build-initramfs.sh`：`initramfs-files/` を用いた `initramfs` 再パック
* `infra/qemu/build-rootfs.sh`：`rootfs-files/` を用いた `rootfs.ext4` 生成
* `infra/qemu/boot.sh`：QEMU VM 起動エントリ
* `infra/qemu/initramfs-files/init`：擬似 FS と `/run` の `tmpfs` 確保、`chroot` 経由の `kron-startd` 自動起動、`PATH` 設定、条件付き `switch_root` / シェルフォールバック
* `infra/qemu/rootfs-files/`：`kron-startd`、`kron-check-boot`、`os-release`
* `infra/qemu/artifacts/`：生成物（`bzImage`、`initramfs.cpio.gz`、`rootfs.ext4`）
* `infra/qemu/share/`：共有ディレクトリ（`virtfs` / `kron_share` 連携用）

## 3. 基本ワークフロー

1. **ビルド〜起動（必要に応じて `rootfs.ext4` も生成）**

```bash
./infra/qemu/run-vm.sh --with-rootfs
```

2. **成果物のみ作成**

```bash
./infra/qemu/run-vm.sh --no-boot
```

3. **VM 内の疎通・世代遷移確認**

```bash
kron status
kron trial vm-boot-check
kron commit
kron events
kron-check-boot
```

## 4. 同梱とランタイム境界の注意点

* バイナリは共有ライブラリ差異を避けるため静的リンクを優先し、`rootfs.ext4` 側へ配置します。
* 初期検証でルート側が読み取り専用（`ro`）でも動くよう、ソケットは揮発領域（`/run/kron/krond.sock`）に置きます。
* 永続スナップショットは書き込み可能な領域・方式が確定した段階で段階導入します。

## 5. 切り分けメモ

* **`kron` / `kron-check-boot` が見つからない**：`PATH` に `/usr/local/bin` が含まれるか確認します。
* **読み取り専用ルートでの起動失敗**：`/run` および `/run/kron` が `tmpfs` として確保されているか確認します。
* **所有権のズレ**：`root` 作成が残った成果物や作業ディレクトリは、`run-vm.sh` の所有権回収でホストユーザーへ揃えます。
* **一時ファイルの残骸**：動作確認後はルート直下の `tmp.sh` などを片付けます。

## 6. 段階導入のガードレール

* **Phase 1（完了）**：ブート境界と基本起動の確認。
* **Phase 2（進行中）**：`krond` 常駐化、`kron` の薄いクライアント化、旧擬似シェル系撤去、JSON 出力対応。
* **Phase 3（後続）**：共有操作口・ブリッジを介した外部フロントエンド接続。
