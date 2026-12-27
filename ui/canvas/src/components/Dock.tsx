import type { NodeSnapshot } from "../types/snapshot";
import type { ModalId } from "./IconRail";

interface DockProps {
    snapshot: NodeSnapshot;
    activeModal: ModalId | null;
    onTogglePalette: () => void;
    onToggleModal: (id: ModalId) => void;
}

export function Dock({
    snapshot,
    activeModal,
    onTogglePalette,
    onToggleModal
}: DockProps) {
    const cntStr = snapshot.counter === null ? "--" : snapshot.counter.toLocaleString();

    return (
        <footer className="dock-wrap" aria-label="Dock">
            <button className="dock-btn mono" type="button" onClick={onTogglePalette}>
                [ ⌘ 操作 ]
            </button>
            {(
                [
                    ["memory", "記憶", "(境界)"],
                    ["thought", "思考", "(仮案)"],
                    ["mesh", "連鎖", "(共有)"],
                    ["generation", "世代", "(確定)"],
                    ["attunement", "調律", "(縮退)"]
                ] as const
            ).map(([id, label, sub]) => (
                <button
                    key={id}
                    className="dock-btn"
                    type="button"
                    aria-pressed={activeModal === id}
                    onClick={() => onToggleModal(id)}
                >
                    {label}
                    <span className="muted" style={{ fontSize: 10 }}>
                        {sub}
                    </span>
                </button>
            ))}
            <span className="sep">|</span>
            <span className="dock-summary mono">{cntStr} ▲ | 巻き戻し不可</span>
        </footer>
    );
}
