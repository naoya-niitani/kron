import type { NodeSnapshot, PeerSnapshot, PeerTone, SnapshotPhase } from "../types/snapshot";

const DEFAULT_SOCKET = "/run/kron/krond.sock";
const VALID_PHASES: SnapshotPhase[] = ["Stable", "Trial", "Degraded", "Disconnected"];
const VALID_TONES: PeerTone[] = ["teal", "amber", "stale"];

export interface BridgeFetchResult {
    snapshot: NodeSnapshot;
    source: "bridge" | "disconnected";
    error?: string;
}

export function createDisconnectedSnapshot(socket = DEFAULT_SOCKET): NodeSnapshot {
    return {
        connected: false,
        phase: "Disconnected",
        gen: null,
        load_sample: null,
        counter: null,
        socket,
        utc: "--:-- UTC",
        peers: []
    };
}

function normalizePeer(raw: unknown): PeerSnapshot | null {
    if (!raw || typeof raw !== "object") return null;
    const obj = raw as Record<string, unknown>;
    if (typeof obj.id !== "string" || typeof obj.state !== "string") return null;

    const tone: PeerTone =
        typeof obj.tone === "string" && VALID_TONES.includes(obj.tone as PeerTone)
            ? (obj.tone as PeerTone)
            : "stale";
    const surplus = typeof obj.surplus === "string" ? obj.surplus : "--";
    const fresh = typeof obj.fresh === "number" && Number.isFinite(obj.fresh) ? obj.fresh : 0;

    return { id: obj.id, state: obj.state, tone, surplus, fresh };
}

export function parseNodeSnapshot(raw: unknown, fallbackSocket = DEFAULT_SOCKET): NodeSnapshot | null {
    if (!raw || typeof raw !== "object") return null;
    const obj = raw as Record<string, unknown>;

    const socket = typeof obj.socket === "string" && obj.socket.length > 0 ? obj.socket : fallbackSocket;
    const connected = obj.connected === true;

    const phase: SnapshotPhase =
        typeof obj.phase === "string" && VALID_PHASES.includes(obj.phase as SnapshotPhase)
            ? (obj.phase as SnapshotPhase)
            : connected
                ? "Stable"
                : "Disconnected";

    if (!connected || phase === "Disconnected") {
        return {
            ...createDisconnectedSnapshot(socket),
            utc: typeof obj.utc === "string" ? obj.utc : "--:-- UTC"
        };
    }

    const gen = typeof obj.gen === "number" && Number.isFinite(obj.gen) ? obj.gen : null;
    const loadSample =
        typeof obj.load_sample === "number" && Number.isFinite(obj.load_sample)
            ? obj.load_sample
            : null;
    const counter =
        typeof obj.counter === "number" && Number.isFinite(obj.counter) ? obj.counter : null;
    const utc = typeof obj.utc === "string" ? obj.utc : "--:-- UTC";
    const peers = Array.isArray(obj.peers)
        ? obj.peers.map(normalizePeer).filter((p): p is PeerSnapshot => p !== null)
        : [];

    return {
        connected: true,
        phase,
        gen,
        load_sample: loadSample,
        counter,
        socket,
        utc,
        peers
    };
}

export async function fetchBridgeSnapshot(options?: {
    url?: string;
    socket?: string;
    timeoutMs?: number;
    signal?: AbortSignal;
}): Promise<BridgeFetchResult> {
    const socket = options?.socket ?? DEFAULT_SOCKET;
    const url = options?.url ?? (import.meta.env.VITE_KRON_SNAPSHOT_URL as string | undefined);

    if (!url) {
        return {
            snapshot: createDisconnectedSnapshot(socket),
            source: "disconnected",
            error: "VITE_KRON_SNAPSHOT_URL is not configured"
        };
    }

    const controller = new AbortController();
    const timeoutMs = options?.timeoutMs ?? 2500;
    const timer = window.setTimeout(() => controller.abort(), timeoutMs);

    const onAbort = () => controller.abort();
    options?.signal?.addEventListener("abort", onAbort, { once: true });

    try {
        const res = await fetch(url, {
            method: "GET",
            headers: { Accept: "application/json" },
            cache: "no-store",
            signal: controller.signal
        });

        if (!res.ok) {
            return {
                snapshot: createDisconnectedSnapshot(socket),
                source: "disconnected",
                error: `HTTP ${res.status}`
            };
        }

        const json: unknown = await res.json();
        const parsed = parseNodeSnapshot(json, socket);
        if (!parsed) {
            return {
                snapshot: createDisconnectedSnapshot(socket),
                source: "disconnected",
                error: "Invalid snapshot payload"
            };
        }

        return { snapshot: parsed, source: "bridge" };
    } catch (err) {
        return {
            snapshot: createDisconnectedSnapshot(socket),
            source: "disconnected",
            error: err instanceof Error ? err.message : "Bridge fetch failed"
        };
    } finally {
        window.clearTimeout(timer);
        options?.signal?.removeEventListener("abort", onAbort);
    }
}
