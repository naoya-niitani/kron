// 🌟 1. ビルドされた WASM パッケージから関数をインポート
import initWasm, { init_os, sys_write_file, sys_read_file } from '../dist/wasm/sys.js';

const terminal = document.querySelector<HTMLDivElement>('#terminal')!;

const printLine = (text: string, color = '#33ff33') => {
  const line = document.createElement('div');
  line.style.color = color;
  line.innerHTML = text;
  terminal.appendChild(line);
  terminal.scrollTop = terminal.scrollHeight;
};

const bootSequence = async () => {
  printLine('Initializing Kron OS Boot Sequence...');
  await new Promise((r) => setTimeout(r, 600));

  printLine('Loading Rust WASM Kernel...', '#88ff88');

  try {
    // 🌟 2. WASM バイナリをブラウザメモリにロードして初期化
    await initWasm();

    // 🌟 3. OSの初期化 (内部で VFS が作られ、/var に JsFsDriver がマウントされる)
    init_os();
    printLine('  -> [OK] Kernel Loaded & VFS Mounted', '#00ffff');
  } catch (e) {
    printLine(`  -> [ERROR] Failed to load Kernel: ${e}`, '#ff3333');
    return;
  }

  await new Promise((r) => setTimeout(r, 400));

  printLine('Testing E2E Storage I/O...', '#88ff88');

  try {
    // 🌟 4. E2Eテスト: WASM 経由でファイルを作成・読み込み
    const testPath = '/var/hello.txt';
    const testMessage = 'Hello from Rust WASM VFS!';

    // ✍️ 書き込み (Rust -> JS の localStorage へ)
    const testData = new TextEncoder().encode(testMessage);
    sys_write_file(testPath, testData);
    printLine(`  -> [OK] Wrote to ${testPath} via WASM`, '#00ffff');

    // 📖 読み込み (Rust -> JS の localStorage から取得)
    const readData = sys_read_file(testPath);
    const readStr = new TextDecoder().decode(readData);
    printLine(`  -> [OK] Read from ${testPath}: "${readStr}"`, '#00ffff');
  } catch (e) {
    printLine(`  -> [ERROR] I/O Test Failed: ${e}`, '#ff3333');
  }

  printLine('Mounting Cloud File Systems...', '#88ff88');

  // WebDAV (Mock Cloud) へのヘルスチェック
  try {
    const res = await fetch('/api/health');

    if (res.ok) {
      const data = await res.json();
      printLine(`  -> [OK] ${data.message}`, '#00ffff');
    } else {
      printLine(`  -> [WARN] Cloud API responded with status: ${res.status}`, '#ffaa00');
    }
  } catch {
    printLine('  -> [ERROR] Failed to connect to Cloud API.', '#ff3333');
  }

  await new Promise((r) => setTimeout(r, 800));

  printLine('<br/>Welcome to Kron OS v5.0', '#ffffff');
  printLine('Type "help" for a list of available commands.<br/>', '#aaaaaa');

  printLine('root@kron:/$ <span class="blink">_</span>');
};

bootSequence();
