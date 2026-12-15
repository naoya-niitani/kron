# KRON

> **Rust + Linux Kernel Node OS & Autonomous Distributed Substrate**  
> Built in 15–30 minute timeboxed iterations — incremental, verifiable, and non-regressive.

`kron` is a node-centric operating system and autonomous distributed substrate grounded in **Rust** and the **Linux kernel**. Rather than treating nodes as disposable stateless workers or building heavyweight monoliths upfront, `kron` starts from minimal boot and CUI toward a lightweight desktop UI base, while enforcing strict generation transitions (`Trial` / `Commit` / `Rollback`), three-layer data boundaries, non-decreasing monotone counters, local inference, overload auto-brake control, direct peer links, and verifiable hash-chain ledgers.

---

## Core Pillars

| Domain | Mechanism & Boundary |
| :--- | :--- |
| **OS & UI Progression** | Minimal boot and CUI shell first, scaling progressively toward screen output and a desktop UI base |
| **Generation & 3-Layer Boundary** | `Trial` / `Commit` / `Rollback` transitions isolating generation-managed state, metabolic data, and local secrets / monotone counters |
| **Monotone & Ledger Integrity** | Rollback-resistant monotone counters and hash-chain ledger proofs that never rewind across generation reverts |
| **Autonomy & Mesh Control** | Local AI inference, overload auto-brake safeguards, direct node communication, surplus sharing, and fault recovery |

---

## Architecture & Execution Model

```mermaid
flowchart LR
    UI["Experience Layer\n(CUI / Desktop UI)"] --> CORE["Node Core (Rust)\nGenerations · 3-Layer Boundary\nAuto-Brake · Local AI"]
    CORE --> MESH["Distributed & Proof\nPeer Links · Surplus Share\nHash-Chain Ledger"]
    CORE <--> KERNEL["Linux Kernel Base\nProcess · Memory · I/O · Net"]

```

* **Short Timeboxed Cycles:** Every step fits a 15–30 minute slot — one test, one state transition, one boot/UI check, or one focused doc update.
* **No Rigid Waterfall Gates:** Avoid over-engineering phases before the code speaks; feed empirical findings back into design and scope continuously.
* **Controlled Spikes:** Experimental ideas are welcome — test small in isolated branches (`spike/*`) when safe, or park heavy dependencies without stalling the core path.

---

## Workspace Layout

```text
kron/
├── .devcontainer/
├── .vscode/
├── core/               # `kron_core`: Pure node state, 3-layer boundary, events, peers & autonomy
├── cli/                # `cli`: Virtual-FS REPL / single-shot CLI, /proc sampling, raw TTY input
├── docs/               # Architecture, PoC plan, environment, and `command.md` spec
├── infra/
├── tools/
├── Cargo.toml
├── rust-toolchain.toml
└── README.md
```

---

## Current Status (Implemented vs. Upcoming)

| Status | Scope | Details |
| :--- | :--- | :--- |
| **Implemented & Tested** | **`kron_core` ([core/src/lib.rs](core/src/lib.rs))** | `Stable` / `Trial` / `Rollback` FSM, 3-layer boundary (`GenerationBound`, `Metabolic`, `IrreversibleCounter`, `IrreversibleSecret`), bounded event ring buffer + kind/limit queries, `PeerState` / `PeerClusterSummary` staleness tracking, deterministic `AutonomyPolicy` / `evaluate_autonomy` / `step_autonomy` (17 unit tests) |
| **Implemented & Tested** | **`cli` ([cli/src/main.rs](cli/src/main.rs))** | Virtual FS (`/`, `/state`, `/generations`, `/layers`, `/events`, `/proc`, `/peers`, `/tmp`), navigation/file/node/cluster commands ([docs/command.md](docs/command.md)), `/proc/loadavg` & `/proc/meminfo` sampling, raw Linux TTY line editing with non-TTY fallback (12 unit tests) |
| **Upcoming PoC Steps** | **Runtime & Distribution** | Actual 2-node network transport, isolated worker / local AI inference hookup, append-only hash-chain ledger verification, fault injection, and minimal Linux boot / GUI entry |

---

## Quick Start (15–30 Min Loop)

1. **Enter the `node` environment** (`infra/docker/node` / Dev Container).
2. **Pick one atomic target** achievable in 15–30 minutes (e.g., a single test, a monotone counter guard, or a CLI command).
3. **Verify & record** with `cargo fmt --check`, `cargo clippy --workspace --all-targets`, and `cargo test --workspace`, then sync any shifted premises in `docs/`.
