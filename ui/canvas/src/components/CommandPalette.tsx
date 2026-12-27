import type { MockCmd } from "../App";

interface CommandPaletteProps {
    open: boolean;
    statusText: string;
    onDispatch: (cmd: MockCmd) => void;
}

export function CommandPalette({ open, statusText, onDispatch }: CommandPaletteProps) {
    if (!open) return null;

    return (
        <aside className="cmdk" aria-label="Command palette">
            <div style={{ fontSize: 11.5, fontWeight: 600 }}>世代・同期操作（モック：すべて成功）</div>
            <div className="muted" style={{ fontSize: 10.5 }}>
                どれを押しても不可逆カウンタは +1 されます
            </div>
            <div className="cmdk-list">
                <button type="button" className="cmdk-item" onClick={() => onDispatch("trial")}>
                    <span>
                        <strong>trial</strong> — 仮の状態を試す
                    </span>
                    <span className="pill">可逆</span>
                </button>
                <button type="button" className="cmdk-item" onClick={() => onDispatch("commit")}>
                    <span>
                        <strong>commit</strong> — 世代を確定（#gen+1）
                    </span>
                    <span className="pill warn">確定</span>
                </button>
                <button type="button" className="cmdk-item" onClick={() => onDispatch("rollback")}>
                    <span>
                        <strong>rollback</strong> — 試行を破棄して戻す
                    </span>
                    <span className="pill">可逆</span>
                </button>
                <button type="button" className="cmdk-item" onClick={() => onDispatch("tick")}>
                    <span>
                        <strong>tick</strong> — 拍動を1つ進める
                    </span>
                    <span className="pill warn">前進</span>
                </button>
            </div>
            <div className="mono" style={{ marginTop: 8, fontSize: 10.5, color: "var(--teal)" }}>
                {statusText}
            </div>
        </aside>
    );
}
