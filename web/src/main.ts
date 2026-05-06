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

  printLine('Loading Rust WASM Kernel... [OK]', '#88ff88');
  await new Promise((r) => setTimeout(r, 400));

  printLine('Mounting Virtual File Systems...', '#88ff88');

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

  printLine('<br/>Welcome to Kron OS', '#ffffff');
  printLine('Type "help" for a list of available commands.<br/>', '#aaaaaa');

  printLine('root@kron:/$ <span class="blink">_</span>');
};

bootSequence();
