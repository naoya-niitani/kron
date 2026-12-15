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
├── .github/
├── .vscode/
├── docs/
├── infra/
├── src/
├── Cargo.toml
├── rust-toolchain.toml
└── README.md

```

---

## Quick Start (15–30 Min Loop)

1. **Enter the `node` environment** (`infra/node` / Dev Container in `~/dev/kron`).
2. **Pick one atomic target** achievable in 15–30 minutes (e.g., a single test, a monotone counter guard, or a minimal boot/UI check).
3. **Verify & record** with `cargo test` / `cargo clippy`, commit cleanly, and sync any shifted premises in `docs/`.
