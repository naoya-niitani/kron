export type ModalId =
    | "node"
    | "timeline"
    | "terminal"
    | "storage"
    | "trash"
    | "memory"
    | "thought"
    | "mesh"
    | "generation"
    | "attunement";

export type ToggleWindowId = "win-notes" | "win-peers";

interface IconRailProps {
    activeModal: ModalId | null;
    openWindows: Record<ToggleWindowId, boolean>;
    onToggleModal: (id: ModalId) => void;
    onToggleWindow: (id: ToggleWindowId) => void;
}

export function IconRail({
    activeModal,
    openWindows,
    onToggleModal,
    onToggleWindow
}: IconRailProps) {
    return (
        <nav className="icon-rail" aria-label="Desktop icons">
            <button
                className="rail-item"
                type="button"
                aria-pressed={activeModal === "node"}
                onClick={() => onToggleModal("node")}
            >
                <svg viewBox="0 0 24 24">
                    <circle cx="12" cy="12" r="3" />
                    <circle cx="5" cy="7" r="2" />
                    <circle cx="19" cy="7" r="2" />
                    <circle cx="12" cy="20" r="2" />
                    <path d="M7 8l3 2M17 8l-3 2M12 15v3" />
                </svg>
                <span>Node (local)</span>
                <span className="rail-sub">現在地・健全性</span>
            </button>

            <button
                className="rail-item"
                type="button"
                aria-pressed={openWindows["win-notes"]}
                onClick={() => onToggleWindow("win-notes")}
            >
                <svg viewBox="0 0 24 24">
                    <path d="M6 3h9l4 4v14H6z" />
                    <path d="M15 3v4h4M9 12h6M9 16h4" />
                </svg>
                <span>Drafts</span>
                <span className="rail-sub">下書きメモ</span>
            </button>

            <button
                className="rail-item"
                type="button"
                aria-pressed={openWindows["win-peers"]}
                onClick={() => onToggleWindow("win-peers")}
            >
                <svg viewBox="0 0 24 24">
                    <circle cx="12" cy="12" r="2.5" />
                    <circle cx="5" cy="9" r="2" />
                    <circle cx="19" cy="9" r="2" />
                    <circle cx="12" cy="19" r="2" />
                    <path d="M7 10l3 1.5M17 10l-3 1.5M12 14.5V17" />
                </svg>
                <span>Peers</span>
                <span className="rail-sub">周辺ノード</span>
            </button>

            <button
                className="rail-item"
                type="button"
                aria-pressed={activeModal === "timeline"}
                onClick={() => onToggleModal("timeline")}
            >
                <svg viewBox="0 0 24 24">
                    <circle cx="12" cy="12" r="8" />
                    <path d="M12 7v5l3 2" />
                </svg>
                <span>Timeline</span>
                <span className="rail-sub">操作履歴</span>
            </button>

            <button
                className="rail-item"
                type="button"
                aria-pressed={activeModal === "terminal"}
                onClick={() => onToggleModal("terminal")}
            >
                <svg viewBox="0 0 24 24">
                    <rect x="3" y="4" width="18" height="16" rx="2" />
                    <path d="M7 9l3 3-3 3M12 15h5" />
                </svg>
                <span>Terminal</span>
                <span className="rail-sub">CLI 退避口</span>
            </button>

            <button
                className="rail-item"
                type="button"
                aria-pressed={activeModal === "storage"}
                onClick={() => onToggleModal("storage")}
            >
                <svg viewBox="0 0 24 24">
                    <path d="M5 17h14l2-7H3z" />
                    <path d="M6 17v3h12v-3" />
                </svg>
                <span>Storage</span>
                <span className="rail-sub">保存境界</span>
            </button>

            <button
                className="rail-item"
                type="button"
                aria-pressed={activeModal === "trash"}
                onClick={() => onToggleModal("trash")}
            >
                <svg viewBox="0 0 24 24">
                    <path d="M5 7h14M9 7V4h6v3M7 7l1 13h8l1-13" />
                </svg>
                <span>Trash</span>
                <span className="rail-sub">履歴の回収</span>
            </button>
        </nav>
    );
}
