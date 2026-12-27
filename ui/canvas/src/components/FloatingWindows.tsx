import { useState, type PointerEvent } from "react";
import type { NodeSnapshot } from "../types/snapshot";
import type { ToggleWindowId } from "./IconRail";

interface FloatingWindowsProps {
    snapshot: NodeSnapshot;
    openWindows: Record<ToggleWindowId, boolean>;
    onCloseWindow: (id: ToggleWindowId) => void;
}

interface RectState {
    left?: number;
    top?: number;
    right?: number;
    bottom?: number;
    zIndex: number;
}

export function FloatingWindows({
    snapshot,
    openWindows,
    onCloseWindow
}: FloatingWindowsProps) {
    const [topZ, setTopZ] = useState(16);
    const [notesRect, setNotesRect] = useState<RectState>({ zIndex: 15 });
    const [peersRect, setPeersRect] = useState<RectState>({ zIndex: 15 });

    const startDrag = (
        e: PointerEvent<HTMLDivElement>,
        el: HTMLElement | null,
        setRect: (next: RectState) => void
    ) => {
        if ((e.target as HTMLElement).closest("button") || !el) return;
        const nextZ = topZ + 1;
        setTopZ(nextZ);
        const r = el.getBoundingClientRect();
        const startX = e.clientX;
        const startY = e.clientY;
        const origLeft = r.left;
        const origTop = r.top;

        setRect({ left: origLeft, top: origTop, zIndex: nextZ });
        e.currentTarget.setPointerCapture(e.pointerId);

        const onMove = (ev: globalThis.PointerEvent) => {
            setRect({
                left: Math.max(102, Math.min(window.innerWidth - 140, origLeft + (ev.clientX - startX))),
                top: Math.max(36, Math.min(window.innerHeight - 90, origTop + (ev.clientY - startY))),
                zIndex: nextZ
            });
        };
        const onUp = () => {
            window.removeEventListener("pointermove", onMove);
            window.removeEventListener("pointerup", onUp);
        };
        window.addEventListener("pointermove", onMove);
        window.addEventListener("pointerup", onUp);
    };

    return (
        <>
            {openWindows["win-notes"] && (
                <section
                    className="win win-notes"
                    data-phase={snapshot.phase}
                    style={{
                        left: notesRect.left,
                        top: notesRect.top,
                        zIndex: notesRect.zIndex
                    }}
                    aria-label="Notes"
                >
                    <div
                        className="win-titlebar"
                        onPointerDown={(e) => startDrag(e, e.currentTarget.parentElement, setNotesRect)}
                    >
                        <div className="dots">
                            <button
                                type="button"
                                className="dot-btn close"
                                title="閉じる"
                                onClick={() => onCloseWindow("win-notes")}
                            />
                            <span />
                            <span />
                        </div>
                        <div className="win-title">Notes（下書き・非確定）</div>
                        <button
                            type="button"
                            className="win-close"
                            onClick={() => onCloseWindow("win-notes")}
                        >
                            ✕
                        </button>
                    </div>
                    <div className="win-body">
                        <h1 className="notes-heading">思考と余白</h1>
                        <p className="notes-copy">
                            独立したノードが静かにつながる。
                            誰かの余剰が、誰かの力になる。
                            試行を重ね、いつか調和へ。
                        </p>
                    </div>
                </section>
            )}

            {openWindows["win-peers"] && (
                <section
                    className="win win-peers"
                    data-phase={snapshot.phase}
                    style={{
                        left: peersRect.left,
                        top: peersRect.top,
                        right: peersRect.left === undefined ? 124 : "auto",
                        bottom: peersRect.top === undefined ? 92 : "auto",
                        zIndex: peersRect.zIndex
                    }}
                    aria-label="Peers"
                >
                    <div
                        className="win-titlebar"
                        onPointerDown={(e) => startDrag(e, e.currentTarget.parentElement, setPeersRect)}
                    >
                        <div className="dots">
                            <button
                                type="button"
                                className="dot-btn close"
                                title="閉じる"
                                onClick={() => onCloseWindow("win-peers")}
                            />
                            <span />
                            <span />
                        </div>
                        <div className="win-title">Peers（参照のみ）</div>
                        <button
                            type="button"
                            className="win-close"
                            onClick={() => onCloseWindow("win-peers")}
                        >
                            ✕
                        </button>
                    </div>
                    <div className="win-body">
                        {snapshot.peers.length ? (
                            snapshot.peers.map((p) => (
                                <div className="peer-item" key={p.id}>
                                    <span className={`peer-dot ${p.tone}`} />
                                    <span>
                                        {p.id} — {p.state}
                                    </span>
                                </div>
                            ))
                        ) : (
                            <div className="muted" style={{ fontSize: 11.5 }}>
                                周辺ノードなし（単独観測・退避は kron CLI）
                            </div>
                        )}
                    </div>
                </section>
            )}
        </>
    );
}
