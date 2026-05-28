# catchup-simulator

An efficient, orbit-aware catch-up mechanism for delay-tolerant networks.

Replaces MLS's (RFC 9420) centralised Delivery Service with a decentralised equivalent that exploits the predictability of LEO satellite orbital contact windows, without modifying MLS itself.

## Architecture

```
Streams (foundational model)
  └── Dual stream (architecture)
        └── DAG + Merkle + Quorum (mechanisms)
              └── Orbit-aware pre-computation (optimisation)
                    └── MLS (instantiation)
```

## Project Structure

```
src/
├── lib.rs              # Crate root, module declarations
├── main.rs             # Binary entry point
├── dag/                # Hash-linked DAG: Event, EventType, hashing, ordering
├── merkle/             # Binary Merkle tree: construction, leaf ordering, diff
├── quorum/             # Vote counting, proposal lifecycle, commit creation
├── snapshot/           # Snapshot struct, retention, pruning triggers
├── stream/             # Dual-stream: global (synced) + local (private)
├── schedule/           # Contact schedule, peer ordering, delivery mode selection
├── mls_interface/      # DS→MLS boundary: apply_commit, self_update (mock for testing)
├── sync/               # Window exchange protocol: pre-comp, normal/short modes
└── node/               # Per-node state, three-phase window lifecycle, reconnection
tests/
└── integration.rs      # Multi-node end-to-end scenarios
```

## Module Dependency Order

Build and test bottom-up:

1. **dag:** no internal dependencies (start here)
2. **merkle:** depends on `dag` (needs events + hashes)
3. **quorum:** depends on `dag` (reads Vote/Reject events)
4. **snapshot:** depends on `dag`, `quorum` (captures post-epoch state)
5. **stream:** depends on `dag` (wraps event sequences)
6. **schedule:** no protocol dependencies (pure schedule logic)
7. **mls_interface:** no internal dependencies (trait + mock)
8. **sync:** depends on `merkle`, `schedule` (exchange protocol)
9. **node:** depends on everything (orchestrator)

## Key Design Decisions

- **Merkle only**: diffs are always pre-computable from predictable orbits
- **No timestamps**: Epoch numbers as logical time, avoids clock sync across constellation
- **Two delivery modes**: Normal (2 RTT) / Short (optimistic push), selected by window duration
- **MLS as black box**: DS layer handles liveness and ordering only; never touches key material

## Getting Started

```bash
cargo test              # Run all tests
cargo test dag          # Run only dag module tests
```

## Dependencies

| Crate | Purpose |
|-------|---------|
| `sha2` | SHA-256 hashing for events and Merkle nodes |
| `serde` + `bincode` | Canonical serialisation for deterministic hashing |
| `rs-merkle` | Merkle tree construction and proof generation |
| `sgp4` | TLE/orbital mechanics for contact trace generation |
| `thiserror` | Ergonomic error types |