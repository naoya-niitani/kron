# KRON

```bash

      ░░░░██████████░░░░
    ░░██▒▒▒▒▒▒▒▒▒▒▒▒██░░
  ░░██▒▒██▒▒▒▒▒▒▒▒██▒▒██░░         _
  ██▒▒▒▒▒▒██▒▒▒▒██▒▒▒▒▒▒██      | | ___ __ ___  _ __
  ██▒▒▒▒▒▒▒▒████▒▒▒▒▒▒▒▒██      | |/ / '__/ _ \| '_ \
  ██▒▒▒▒▒▒██▒▒▒▒██▒▒▒▒▒▒██      |   <| | | (_) | | | |
  ░░██▒▒██▒▒▒▒▒▒▒▒██▒▒██░░      |_|\_\_|  \___/|_| |_|
    ░░██▒▒▒▒▒▒▒▒▒▒▒▒██░░
      ░░░░██████████░░░░

```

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
├── docs/               # Architecture, FHS VFS, boot/UI, PoC plan, CLI & extension specs
├── infra/
├── tools/
├── Cargo.toml
├── rust-toolchain.toml
└── README.md
```

Key design specs in `docs/`:
* [`docs/architecture.md`](docs/architecture.md) — Module layout, layered dependencies, and release package architecture
* [`docs/filesystem.md`](docs/filesystem.md) — Debian / FHS-aligned virtual filesystem hierarchy
* [`docs/boot-and-ui.md`](docs/boot-and-ui.md) — Minimal boot stages, core services, and UI entry state model
* [`docs/command.md`](docs/command.md) — CLI / REPL commands, FHS paths, error/exit conventions, and keybindings
* [`docs/extensions.md`](docs/extensions.md) — Boundary contracts for workers/local AI, peer links, ledger, and boot/UI
* [`docs/poc.md`](docs/poc.md) — PoC progress and post-quota iteration steps

---

## Current Status (Implemented vs. Upcoming)

| Status | Scope | Details |
| :--- | :--- | :--- |
| **Implemented & Tested** | **`kron_core` ([core/src/lib.rs](core/src/lib.rs))** | `Stable` / `Trial` / `Rollback` FSM, 3-layer boundary (`GenerationBound`, `Metabolic`, `IrreversibleCounter`, `IrreversibleSecret`), bounded event ring buffer + kind/limit queries, `PeerState` / `PeerClusterSummary` staleness tracking, deterministic `AutonomyPolicy` / `evaluate_autonomy` / `step_autonomy` (17 unit tests) |
| **Implemented & Tested** | **`cli` ([cli/src/main.rs](cli/src/main.rs))** | Virtual FS navigation/file/node/cluster commands ([docs/command.md](docs/command.md)), `/proc/loadavg` & `/proc/meminfo` sampling, raw Linux TTY line editing with non-TTY fallback (12 unit tests) |
| **Specs Ready / Implementation Paused** | **FHS VFS, Boot/UI & Extensions** | Design specs consolidated in `docs/` (`filesystem.md`, `boot-and-ui.md`, `command.md`, `extensions.md`, `architecture.md`, `poc.md`); implementation resumes in micro-iterations once API quota recovers |
| **Upcoming PoC Steps** | **Runtime & Distribution** | FHS path migration, boot/service/UI entry state model, actual 2-node network transport, isolated worker / local AI inference hookup, append-only hash-chain ledger verification, and fault injection |

---

## Quick Start (15–30 Min Loop)

1. **Enter the `node` environment** (`infra/docker/node` / Dev Container).
2. **Pick one atomic target** achievable in 15–30 minutes (e.g., a single test, a monotone counter guard, or a CLI command).
3. **Verify & record** with `cargo fmt --check`, `cargo clippy --workspace --all-targets`, and `cargo test --workspace`, then sync any shifted premises in `docs/`.
