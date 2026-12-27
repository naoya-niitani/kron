import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import type { MockCmd } from "../App";
import type { NodeSnapshot } from "../types/snapshot";
import type { ModalId } from "./IconRail";

export interface EventEntry {
    ts: string;
    kind: "sync" | "tick" | "gen";
    label: string;
    detail: string;
}

export interface TermEntry {
    type: "cmd" | "ok";
    text: string;
}

interface InspectorModalProps {
    modal: ModalId | null;
    snapshot: NodeSnapshot;
    eventsLog: EventEntry[];
    termHistory: TermEntry[];
    onClose: () => void;
    onDispatch: (cmd: MockCmd) => void;
    onRunCli: (raw: string) => void;
    onClearEvents: () => void;
    onSetLoad: (load: number) => void;
    onForcePhase: (phase: "Stable" | "Degraded") => void;
}

const TITLES: Record<ModalId, string> = {
    node: "Node (local) — 状態インスペクタ",
    timeline: "Timeline — イベントフィルタ＆履歴",
    terminal: "Terminal — kron CLI 退避コンソール",
    storage: "Storage — ランタイム境界マップ",
    trash: "Trash — バッファ回収キュー",
    memory: "記憶 — 3層データ境界図",
    thought: "思考 — 仮案ゲート（Draft -> Trial）",
    mesh: "連鎖 — ピア余剰＆鮮度テーブル",
    generation: "世代 — Trial / Commit / Rollback 制御",
    attunement: "調律 — 負荷ブレーキ＆縮退テスト"
};

export function InspectorModal({
    modal,
    snapshot,
    eventsLog,
    termHistory,
    onClose,
    onDispatch,
    onRunCli,
    onClearEvents,
    onSetLoad,
    onForcePhase
}: InspectorModalProps) {
    const [timelineFilter, setTimelineFilter] = useState<"all" | "gen" | "tick" | "sync">("all");
    const [draftText, setDraftText] = useState(
        "外周メモ: ローカル AI の要約案を Trial で検証してから Commit する。"
    );
    const [redact, setRedact] = useState(true);
    const [schemaOk, setSchemaOk] = useState(true);
    const [termInput, setTermInput] = useState("");
    const [cmdHistory, setCmdHistory] = useState<string[]>([]);
    const [historyIdx, setHistoryIdx] = useState(-1);
    const [trashItems, setTrashItems] = useState([
        { id: "ev-1", label: "確認済みイベント #4102 (Tick)", checked: true },
        { id: "ev-2", label: "破棄済み下書きスニペット (outer-draft)", checked: true },
        { id: "ev-3", label: "期限切れピア観測キャッシュ (peer-09)", checked: false }
    ]);
    const termInputRef = useRef<HTMLInputElement | null>(null);

    useEffect(() => {
        if (modal === "terminal") {
            termInputRef.current?.focus();
        }
    }, [modal]);

    if (!modal) return null;

    const genStr = snapshot.gen === null ? "----" : `#${String(snapshot.gen).padStart(4, "0")}`;
    const cntStr = snapshot.counter === null ? "--" : `${snapshot.counter.toLocaleString()} ▲`;

    const submitTerm = () => {
        const trimmed = termInput.trim();
        if (!trimmed) return;
        setCmdHistory((prev) => [trimmed, ...prev]);
        setHistoryIdx(-1);
        onRunCli(trimmed);
        setTermInput("");
    };

    const onTermKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
        if (e.key === "Enter") {
            submitTerm();
        } else if (e.key === "ArrowUp" && cmdHistory.length > 0) {
            e.preventDefault();
            const next = Math.min(cmdHistory.length - 1, historyIdx + 1);
            setHistoryIdx(next);
            setTermInput(cmdHistory[next]);
        }
    };

    return (
        <section className="win win-modal" data-phase={snapshot.phase} aria-label="Dedicated modal">
            <div className="win-titlebar">
                <div className="dots">
                    <button type="button" className="dot-btn close" title="閉じる" onClick={onClose} />
                    <span />
                    <span />
                </div>
                <div className="win-title">{TITLES[modal]}</div>
                <button type="button" className="win-close" onClick={onClose}>
                    ✕
                </button>
            </div>

            <div className="win-body">
                {modal === "terminal" && (
                    <div className="term-wrap mono">
                        <div className="term-chips">
                            {[
                                "status",
                                "snapshot",
                                "peers",
                                "events",
                                "trial",
                                "commit",
                                "rollback",
                                "tick",
                                "clear"
                            ].map((c) => (
                                <button key={c} type="button" className="btn" onClick={() => onRunCli(c)}>
                                    {c}
                                </button>
                            ))}
                        </div>
                        <div className="term-log">
                            {termHistory.map((h, i) => (
                                <div key={i} className={h.type === "cmd" ? "term-line-cmd" : "term-line-ok"}>
                                    {h.text}
                                </div>
                            ))}
                        </div>
                        <div className="term-input-row">
                            <span style={{ color: "var(--teal)" }}>kron&gt;</span>
                            <input
                                className="term-input mono"
                                type="text"
                                value={termInput}
                                onChange={(e) => setTermInput(e.target.value)}
                                onKeyDown={onTermKeyDown}
                                placeholder="コマンドを入力して Enter（例: status, trial, commit）"
                            />
                        </div>
                    </div>
                )}

                {modal === "node" && (
                    <>
                        <div className="metric-grid mono">
                            <div className="metric-card">
                                <div className="muted">PHASE</div>
                                <div className="metric-val">{snapshot.phase}</div>
                            </div>
                            <div className="metric-card">
                                <div className="muted">GENERATION</div>
                                <div className="metric-val">{genStr}</div>
                            </div>
                            <div className="metric-card">
                                <div className="muted">MONOTONIC</div>
                                <div className="metric-val">{cntStr}</div>
                            </div>
                        </div>
                        <div className="code-box mono">
                            {JSON.stringify(
                                {
                                    ok: true,
                                    connected: snapshot.connected,
                                    socket: snapshot.socket,
                                    load_sample: snapshot.load_sample,
                                    peers: snapshot.peers.length
                                },
                                null,
                                2
                            )}
                        </div>
                    </>
                )}

                {modal === "timeline" && (
                    <>
                        <div className="row" style={{ marginBottom: 10 }}>
                            {(["all", "gen", "tick", "sync"] as const).map((f) => (
                                <button
                                    key={f}
                                    type="button"
                                    className={`btn ${timelineFilter === f ? "primary" : ""}`}
                                    onClick={() => setTimelineFilter(f)}
                                >
                                    {f}
                                </button>
                            ))}
                            <button type="button" className="btn" style={{ marginLeft: "auto" }} onClick={onClearEvents}>
                                表示をクリア (mock)
                            </button>
                        </div>
                        {eventsLog
                            .filter((e) => timelineFilter === "all" || e.kind === timelineFilter)
                            .map((e, i) => (
                                <div className="check-row" key={`${e.ts}-${i}`}>
                                    <span className="mono">
                                        [{e.ts}] <strong>{e.label}</strong>
                                    </span>
                                    <span className="muted mono">{e.detail}</span>
                                </div>
                            ))}
                    </>
                )}

                {modal === "storage" &&
                    [
                        ["/usr/local/bin/krond", "ro (0755)", "単一ライター常駐デーモン"],
                        ["/run/kron/krond.sock", "tmpfs", "NDJSON IPC ソケット"],
                        ["/var/lib/kron", "rw (opt)", "第2段階アトミック復元領域"],
                        ["/dev/vda", "ro", "擬似 VFS なし・外部委譲"]
                    ].map(([p, mode, desc]) => (
                        <div className="mount-row mono" key={p}>
                            <span>{p}</span>
                            <span className="pill">{mode}</span>
                            <span className="muted">{desc}</span>
                        </div>
                    ))}

                {modal === "trash" && (
                    <>
                        {trashItems.map((t, i) => (
                            <label className="check-row" key={t.id}>
                                <span>
                                    <input
                                        type="checkbox"
                                        checked={t.checked}
                                        onChange={(e) =>
                                            setTrashItems((prev) =>
                                                prev.map((item, idx) =>
                                                    idx === i ? { ...item, checked: e.target.checked } : item
                                                )
                                            )
                                        }
                                    />{" "}
                                    {t.label}
                                </span>
                                <span className="pill">回収候補</span>
                            </label>
                        ))}
                        <div className="row" style={{ marginTop: 12 }}>
                            <button
                                type="button"
                                className="btn warn"
                                onClick={() => {
                                    setTrashItems((prev) => prev.filter((item) => !item.checked));
                                    onDispatch("tick");
                                }}
                            >
                                選択項目を回収 (mock ok)
                            </button>
                            <span className="muted mono">counter: {cntStr}</span>
                        </div>
                    </>
                )}

                {modal === "memory" && (
                    <div className="layer-grid">
                        <div className="layer-col">
                            <h4>第1層: 世代連動</h4>
                            <div className="muted">Trial / Commit / Rollback で追従する作業状態。</div>
                        </div>
                        <div className="layer-col">
                            <h4>第2層: 代謝</h4>
                            <div className="muted">負荷サンプルや鮮度キャッシュなど揮発する観測。</div>
                        </div>
                        <div className="layer-col">
                            <h4>第3層: 不可逆</h4>
                            <div className="muted">単調増加カウンタ・監査刻印。巻き戻し禁止。</div>
                        </div>
                    </div>
                )}

                {modal === "thought" && (
                    <>
                        <textarea
                            className="code-box"
                            style={{ width: "100%", height: 96, resize: "vertical" }}
                            value={draftText}
                            onChange={(e) => setDraftText(e.target.value)}
                        />
                        <div className="row" style={{ margin: "10px 0" }}>
                            <label>
                                <input type="checkbox" checked={redact} onChange={(e) => setRedact(e.target.checked)} />{" "}
                                秘匿情報除外済み
                            </label>
                            <label>
                                <input
                                    type="checkbox"
                                    checked={schemaOk}
                                    onChange={(e) => setSchemaOk(e.target.checked)}
                                />{" "}
                                スキーマ検証済み
                            </label>
                        </div>
                        <button type="button" className="btn primary" onClick={() => onDispatch("trial")}>
                            検証ゲートを通過して Trial へ投入 (mock ok)
                        </button>
                    </>
                )}

                {modal === "mesh" &&
                    (snapshot.peers.length ? (
                        snapshot.peers.map((p) => (
                            <div
                                key={p.id}
                                style={{ padding: "7px 0", borderBottom: "1px solid rgba(118, 206, 222, 0.12)" }}
                            >
                                <div className="row" style={{ justifyContent: "space-between" }}>
                                    <strong className="mono">{p.id}</strong>
                                    <span className="mono muted">
                                        {p.surplus} · fresh {p.fresh}%
                                    </span>
                                </div>
                                <div className="bar-track">
                                    <div className={`bar-fill ${p.fresh < 40 ? "warn" : ""}`} style={{ width: `${p.fresh}%` }} />
                                </div>
                            </div>
                        ))
                    ) : (
                        <div className="muted">分断中（単独ノードで継続稼働・mock ok）</div>
                    ))}

                {modal === "generation" && (
                    <>
                        <div className="flow-steps">
                            <div className={`flow-step ${snapshot.phase === "Stable" ? "active" : ""}`}>
                                <strong>Stable</strong>
                                <div className="muted">確定世代 {genStr}</div>
                            </div>
                            <div className={`flow-step ${snapshot.phase === "Trial" ? "active" : ""}`}>
                                <strong>Trial</strong>
                                <div className="muted">可逆な試行中</div>
                            </div>
                            <div className="flow-step">
                                <strong>Commit</strong>
                                <div className="muted">gen+1 へ昇格</div>
                            </div>
                        </div>
                        <div className="row">
                            <button type="button" className="btn" onClick={() => onDispatch("trial")}>
                                trial
                            </button>
                            <button type="button" className="btn primary" onClick={() => onDispatch("commit")}>
                                commit
                            </button>
                            <button type="button" className="btn warn" onClick={() => onDispatch("rollback")}>
                                rollback
                            </button>
                        </div>
                    </>
                )}

                {modal === "attunement" && (
                    <>
                        <label className="mono" style={{ display: "block", marginBottom: 8 }}>
                            モック負荷シミュレーション: <strong>{snapshot.load_sample ?? "--"}%</strong>
                            <input
                                type="range"
                                min={0}
                                max={100}
                                value={snapshot.load_sample ?? 22}
                                onChange={(e) => onSetLoad(Number(e.target.value))}
                                style={{ width: "100%", marginTop: 6 }}
                            />
                        </label>
                        <div className="row">
                            <button type="button" className="btn warn" onClick={() => onForcePhase("Degraded")}>
                                Degraded へ縮退切替 (mock)
                            </button>
                            <button type="button" className="btn primary" onClick={() => onForcePhase("Stable")}>
                                Stable へ復帰 (mock)
                            </button>
                        </div>
                    </>
                )}
            </div>
        </section>
    );
}
