import { useEffect, useState } from "react";
import {
    createDisconnectedSnapshot,
    fetchBridgeSnapshot,
    type BridgeFetchResult
} from "./adapters/bridgeSource";
import { SNAPSHOT_FIXTURES } from "./adapters/fixtureSource";
import { AtomField } from "./components/AtomField";
import { CommandPalette } from "./components/CommandPalette";
import { Dock } from "./components/Dock";
import { FloatingWindows } from "./components/FloatingWindows";
import { IconRail, type ModalId, type ToggleWindowId } from "./components/IconRail";
import { InspectorModal, type EventEntry, type TermEntry } from "./components/InspectorModal";
import { MenuBar } from "./components/MenuBar";
import type { NodeSnapshot, SnapshotPhase } from "./types/snapshot";
import "./styles/canvas.css";

export type MockCmd = "trial" | "commit" | "rollback" | "tick";
type SourceMode = "fixture" | "bridge";

const PHASES: SnapshotPhase[] = ["Stable", "Trial", "Degraded", "Disconnected"];
const BRIDGE_POLL_MS = 3000;

export function App() {
    const [sourceMode, setSourceMode] = useState<SourceMode>(() =>
        import.meta.env.VITE_KRON_SNAPSHOT_URL ? "bridge" : "fixture"
    );
    const [selectedFixture, setSelectedFixture] = useState<SnapshotPhase>("Stable");
    const [snapshot, setSnapshot] = useState<NodeSnapshot>(() =>
        import.meta.env.VITE_KRON_SNAPSHOT_URL
            ? createDisconnectedSnapshot()
            : structuredClone(SNAPSHOT_FIXTURES.Stable)
    );
    const [bridgeMeta, setBridgeMeta] = useState<BridgeFetchResult>({
        snapshot: createDisconnectedSnapshot(),
        source: "disconnected",
        error: import.meta.env.VITE_KRON_SNAPSHOT_URL
            ? "waiting for initial poll"
            : "VITE_KRON_SNAPSHOT_URL is not configured"
    });
    const [activeModal, setActiveModal] = useState<ModalId | null>(null);
    const [paletteOpen, setPaletteOpen] = useState(false);
    const [statusText, setStatusText] = useState("直近: 待機中 (mock-ok)");
    const [openWindows, setOpenWindows] = useState<Record<ToggleWindowId, boolean>>({
        "win-notes": true,
        "win-peers": true
    });
    const [eventsLog, setEventsLog] = useState<EventEntry[]>([
        { ts: "22:55:01", kind: "sync", label: "同期完了", detail: "mock ok · gen #0042" },
        { ts: "22:54:40", kind: "tick", label: "拍動", detail: "counter +1" },
        { ts: "22:53:12", kind: "gen", label: "試行開始", detail: "phase -> Trial" }
    ]);
    const [termHistory, setTermHistory] = useState<TermEntry[]>([
        { type: "ok", text: "kron CLI escape ready (mock mode: no fake VFS)" },
        {
            type: "ok",
            text: "try: help | status | snapshot | peers | trial | commit | rollback | tick | events | clear"
        }
    ]);

    const pushEvent = (kind: EventEntry["kind"], label: string, detail: string) => {
        const ts = new Date().toISOString().slice(11, 19);
        setEventsLog((prev) => [{ ts, kind, label, detail }, ...prev].slice(0, 12));
    };

    useEffect(() => {
        const onKeyDown = (e: KeyboardEvent) => {
            if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
                e.preventDefault();
                setPaletteOpen((prev) => !prev);
            } else if (e.key === "Escape") {
                setPaletteOpen(false);
                setActiveModal(null);
            }
        };
        window.addEventListener("keydown", onKeyDown);
        return () => window.removeEventListener("keydown", onKeyDown);
    }, []);

    useEffect(() => {
        if (sourceMode !== "bridge") return;

        let active = true;
        const controller = new AbortController();

        const poll = async () => {
            const result = await fetchBridgeSnapshot({ signal: controller.signal });
            if (!active) return;
            setBridgeMeta(result);
            setSnapshot(result.snapshot);
            setStatusText(
                result.source === "bridge"
                    ? `bridge: ${result.snapshot.phase} #${result.snapshot.gen ?? "----"}`
                    : `disconnected: ${result.error ?? "no bridge"}`
            );
        };

        void poll();
        const timer = window.setInterval(() => {
            void poll();
        }, BRIDGE_POLL_MS);

        return () => {
            active = false;
            controller.abort();
            window.clearInterval(timer);
        };
    }, [sourceMode]);

    const dispatchMock = (cmd: MockCmd) => {
        if (sourceMode === "bridge") {
            setStatusText("bridge モード中は読み取り専用です（操作は kron CLI へ退避）");
            return;
        }

        setSnapshot((prev) => {
            const nextCounter = (prev.counter ?? 0) + 1;
            const beforeGen = prev.gen ?? 42;
            let nextPhase = prev.phase;
            let nextGen = prev.gen;
            let nextLoad = prev.load_sample ?? 24;
            let summary = "";

            if (cmd === "trial") {
                nextPhase = "Trial";
                nextLoad = Math.min(95, nextLoad + 12);
                summary = "Trial 開始（カウンタ +1）";
            } else if (cmd === "commit") {
                nextGen = beforeGen + 1;
                nextPhase = "Stable";
                nextLoad = Math.max(12, nextLoad - 8);
                summary = `Commit 完了: #${String(beforeGen).padStart(4, "0")} -> #${String(nextGen).padStart(4, "0")}`;
            } else if (cmd === "rollback") {
                nextPhase = "Stable";
                nextLoad = Math.max(14, nextLoad - 6);
                summary = "Rollback 完了: Trial 破棄（カウンタ維持）";
            } else {
                nextLoad = Math.min(95, Math.max(10, nextLoad + 3));
                summary = `Tick 前進: ${nextCounter.toLocaleString()} ▲`;
            }

            setStatusText(`直近: ${summary}`);
            pushEvent(cmd === "tick" ? "tick" : "gen", `cmd:${cmd}`, summary);
            return {
                ...prev,
                connected: true,
                phase: nextPhase,
                gen: nextGen,
                load_sample: nextLoad,
                counter: nextCounter
            };
        });
    };

    const runCli = (raw: string) => {
        const line = raw.trim();
        if (!line) return;
        const parts = line.split(/\s+/);
        const cmd = parts[0] === "kron" ? parts[1] || "help" : parts[0];

        setTermHistory((prev) => {
            const base = [...prev, { type: "cmd" as const, text: `kron> ${line}` }];
            if (cmd === "clear") return [];
            if (cmd === "help") {
                return [
                    ...base,
                    {
                        type: "ok" as const,
                        text: "commands: status, snapshot, peers, events, trial, commit, rollback, tick, clear"
                    }
                ];
            }
            if (cmd === "status") {
                return [
                    ...base,
                    {
                        type: "ok" as const,
                        text: JSON.stringify({
                            ok: snapshot.connected,
                            source: sourceMode,
                            phase: snapshot.phase,
                            gen: snapshot.gen,
                            load: snapshot.load_sample,
                            counter: snapshot.counter,
                            escape: `KRON_SOCK=${snapshot.socket} kron --json status`
                        })
                    }
                ];
            }
            if (cmd === "snapshot") {
                return [
                    ...base,
                    {
                        type: "ok" as const,
                        text: JSON.stringify(
                            {
                                ok: snapshot.connected,
                                socket: snapshot.socket,
                                peers: snapshot.peers.length,
                                counter: snapshot.counter
                            },
                            null,
                            2
                        )
                    }
                ];
            }
            if (cmd === "peers") {
                return [
                    ...base,
                    {
                        type: "ok" as const,
                        text: snapshot.peers.length
                            ? snapshot.peers.map((p) => `${p.id}: ${p.state} (${p.surplus})`).join("\n")
                            : "no live peers (escape: kron --json status)"
                    }
                ];
            }
            if (cmd === "events") {
                return [
                    ...base,
                    {
                        type: "ok" as const,
                        text: eventsLog
                            .slice(0, 5)
                            .map((e) => `[${e.ts}] ${e.label} - ${e.detail}`)
                            .join("\n")
                    }
                ];
            }
            if (cmd === "trial" || cmd === "commit" || cmd === "rollback" || cmd === "tick") {
                if (sourceMode === "bridge") {
                    return [
                        ...base,
                        {
                            type: "ok" as const,
                            text: `read-only bridge mode: run '${line}' via kron CLI against ${snapshot.socket}`
                        }
                    ];
                }
                return [...base, { type: "ok" as const, text: `mock-ok: '${line}' accepted (no VFS)` }];
            }
            return [...base, { type: "ok" as const, text: `mock-ok: '${line}' accepted (no VFS)` }];
        });

        if (
            sourceMode === "fixture" &&
            (cmd === "trial" || cmd === "commit" || cmd === "rollback" || cmd === "tick")
        ) {
            dispatchMock(cmd);
        }
    };

    const toggleModal = (id: ModalId) => {
        setActiveModal((prev) => (prev === id ? null : id));
    };

    const toggleWindow = (id: ToggleWindowId) => {
        setOpenWindows((prev) => ({ ...prev, [id]: !prev[id] }));
    };

    return (
        <div className="kron-shell">
            <MenuBar
                snapshot={snapshot}
                paletteOpen={paletteOpen}
                onTogglePalette={() => setPaletteOpen((prev) => !prev)}
            />

            <div className="desktop">
                <AtomField phase={snapshot.phase} connected={snapshot.connected} />

                <IconRail
                    activeModal={activeModal}
                    openWindows={openWindows}
                    onToggleModal={toggleModal}
                    onToggleWindow={toggleWindow}
                />

                <FloatingWindows
                    snapshot={snapshot}
                    openWindows={openWindows}
                    onCloseWindow={(id) => setOpenWindows((prev) => ({ ...prev, [id]: false }))}
                />

                <InspectorModal
                    modal={activeModal}
                    snapshot={snapshot}
                    eventsLog={eventsLog}
                    termHistory={termHistory}
                    onClose={() => setActiveModal(null)}
                    onDispatch={dispatchMock}
                    onRunCli={runCli}
                    onClearEvents={() => {
                        setEventsLog([]);
                        pushEvent("sync", "drain", "mock ok");
                    }}
                    onSetLoad={(load) => {
                        if (sourceMode === "bridge") return;
                        setSnapshot((prev) => ({ ...prev, load_sample: load }));
                    }}
                    onForcePhase={(phase) => {
                        if (sourceMode === "bridge") return;
                        setSnapshot((prev) => ({
                            ...prev,
                            connected: true,
                            phase,
                            load_sample: phase === "Degraded" ? 92 : 24
                        }));
                    }}
                />
            </div>

            <Dock
                snapshot={snapshot}
                activeModal={activeModal}
                onTogglePalette={() => setPaletteOpen((prev) => !prev)}
                onToggleModal={toggleModal}
            />

            <CommandPalette open={paletteOpen} statusText={statusText} onDispatch={dispatchMock} />

            <div
                className={`fixtures ${paletteOpen ? "shifted" : ""}`}
                role="tablist"
                aria-label="Snapshot preview"
            >
                <button
                    type="button"
                    role="tab"
                    aria-selected={sourceMode === "bridge"}
                    title={bridgeMeta.error ?? "bridge"}
                    onClick={() => {
                        setSourceMode("bridge");
                        setSnapshot(createDisconnectedSnapshot());
                    }}
                >
                    Bridge
                </button>
                {PHASES.map((p) => (
                    <button
                        key={p}
                        type="button"
                        role="tab"
                        aria-selected={sourceMode === "fixture" && selectedFixture === p}
                        onClick={() => {
                            setSourceMode("fixture");
                            setSelectedFixture(p);
                            setSnapshot(structuredClone(SNAPSHOT_FIXTURES[p]));
                        }}
                    >
                        {p}
                    </button>
                ))}
            </div>
        </div>
    );
}
