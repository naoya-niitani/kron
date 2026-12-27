export type SnapshotPhase = "Stable" | "Trial" | "Degraded" | "Disconnected";

export type PeerTone = "teal" | "amber" | "stale";

export interface PeerSnapshot {
    id: string;
    state: string;
    tone: PeerTone;
    surplus: string;
    fresh: number;
}

export interface NodeSnapshot {
    connected: boolean;
    phase: SnapshotPhase;
    gen: number | null;
    load_sample: number | null;
    counter: number | null;
    socket: string;
    utc: string;
    peers: PeerSnapshot[];
}
