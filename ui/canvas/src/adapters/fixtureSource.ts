import type { NodeSnapshot, SnapshotPhase } from "../types/snapshot";

export const SNAPSHOT_FIXTURES: Record<SnapshotPhase, NodeSnapshot> = {
    Stable: {
        connected: true,
        phase: "Stable",
        gen: 42,
        load_sample: 22,
        counter: 1048576,
        socket: "/run/kron/krond.sock",
        utc: "22:55 UTC",
        peers: [
            { id: "krond-01 (local)", state: "安定稼働", tone: "teal", surplus: "1.1 GFLOPS", fresh: 96 },
            { id: "peer-02", state: "接続中", tone: "teal", surplus: "2.4 GFLOPS", fresh: 88 },
            { id: "peer-03", state: "処理中", tone: "teal", surplus: "0.6 GFLOPS", fresh: 76 },
            { id: "peer-05", state: "4.2 GFLOPS 余剰", tone: "amber", surplus: "4.2 GFLOPS", fresh: 92 }
        ]
    },
    Trial: {
        connected: true,
        phase: "Trial",
        gen: 43,
        load_sample: 48,
        counter: 1048592,
        socket: "/run/kron/krond.sock",
        utc: "22:56 UTC",
        peers: [
            { id: "krond-01 (local)", state: "試行中", tone: "amber", surplus: "0.9 GFLOPS", fresh: 95 },
            { id: "peer-02", state: "接続中", tone: "teal", surplus: "2.4 GFLOPS", fresh: 85 },
            { id: "peer-05", state: "4.2 GFLOPS 余剰", tone: "amber", surplus: "4.2 GFLOPS", fresh: 90 }
        ]
    },
    Degraded: {
        connected: true,
        phase: "Degraded",
        gen: 43,
        load_sample: 91,
        counter: 1048615,
        socket: "/run/kron/krond.sock",
        utc: "22:57 UTC",
        peers: [{ id: "peer-02", state: "古い観測", tone: "stale", surplus: "0.0 GFLOPS", fresh: 18 }]
    },
    Disconnected: {
        connected: false,
        phase: "Disconnected",
        gen: null,
        load_sample: null,
        counter: null,
        socket: "/run/kron/krond.sock",
        utc: "--:-- UTC",
        peers: []
    }
};
