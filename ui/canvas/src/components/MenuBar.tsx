import type { CSSProperties } from "react";
import type { NodeSnapshot } from "../types/snapshot";

interface MenuBarProps {
    snapshot: NodeSnapshot;
    paletteOpen: boolean;
    onTogglePalette: () => void;
}

export function MenuBar({ snapshot, paletteOpen, onTogglePalette }: MenuBarProps) {
    const load = snapshot.load_sample ?? 24;
    const stride = `${Math.max(0.2, 0.72 - (load / 100) * 0.48).toFixed(2)}s`;
    const genStr = snapshot.gen === null ? "----" : String(snapshot.gen).padStart(4, "0");
    const cntStr = snapshot.counter === null ? "--" : snapshot.counter.toLocaleString();

    return (
        <header className="menubar">
            <div className="menubar-group">
                <span className="brand">kron</span>
                <span className="mono muted">
                    {snapshot.phase.toLowerCase()} // #{genStr}
                </span>
                <span className="mono muted">
                    {snapshot.load_sample === null ? "--% load" : `${snapshot.load_sample}% load`}
                </span>
                <span
                    className="runcat mono"
                    data-phase={snapshot.phase}
                    aria-label="RunCat"
                    style={{ "--stride": stride } as CSSProperties}
                >
                    <span className="runcat-sprite">
                        <svg width="20" height="14" viewBox="0 0 20 14" fill="currentColor">
                            <path
                                className="runcat-tail"
                                d="M3 8 Q0 5 1.5 2.5"
                                stroke="currentColor"
                                strokeWidth="1.4"
                                fill="none"
                                strokeLinecap="round"
                            />
                            <ellipse cx="10" cy="8" rx="4.5" ry="2.6" />
                            <circle cx="15" cy="6.2" r="2.1" />
                            <polygon points="14.2,4.5 15.1,2.6 15.9,4.6" />
                            <line
                                className="runcat-leg-a"
                                x1="7"
                                y1="9.8"
                                x2="5.5"
                                y2="13.2"
                                stroke="currentColor"
                                strokeWidth="1.4"
                                strokeLinecap="round"
                            />
                            <line
                                className="runcat-leg-b"
                                x1="12.5"
                                y1="9.8"
                                x2="14.5"
                                y2="13.2"
                                stroke="currentColor"
                                strokeWidth="1.4"
                                strokeLinecap="round"
                            />
                        </svg>
                    </span>
                </span>
            </div>

            <div className="menubar-group mono muted">
                <span>
                    {snapshot.connected
                        ? `${snapshot.peers.length} peers connected via ${snapshot.socket}`
                        : `disconnected · ${snapshot.socket}`}
                </span>
            </div>

            <div className="menubar-group">
                <span className="mono muted">{snapshot.utc}</span>
                <span className="mono">[ {cntStr} ▲ ]</span>
                <button
                    type="button"
                    className="cmdk-trigger mono"
                    aria-expanded={paletteOpen}
                    onClick={onTogglePalette}
                >
                    ⌘K 操作
                </button>
            </div>
        </header>
    );
}
