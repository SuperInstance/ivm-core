# ivm-core

**Incremental view maintenance with delta-equals-recompute certificates.** Zero dependencies, MIT, edition 2021.

Keep a derived view current by applying signed row deltas (insert +1, delete −1) instead of recomputing — the engine inside differential dataflow / Materialize / Feldera, reduced to its checkable core. Equi-join and group-by views maintain themselves under deltas; `verify()` proves the maintained view equals a from-scratch recompute, exactly, after any delta sequence.

## Why this exists (documented absence)

TRENDING-SCOUT #17 (2026-12-27): mergeable/local-first stores and lightweight IVM are missing in Rust (`mergeable-store` 0 hits; differential-dataflow exists but heavyweight). Name `ivm-core` 404 on crates.io + GitHub SuperInstance 2026-12-27.

## Use

```rust
use ivm_core::{Delta, JoinView};
let mut v = JoinView::new();
v.apply_left(Delta::insert(1, 10));
v.apply_right(Delta::insert(1, 100));
assert!(v.verify()); // incremental == recompute
```

Full API in the crate docs (`cargo doc`); runnable proving ground in
`examples/proving.rs`.

## Near-miss routing — when this is the wrong crate

- Want a full streaming database? Materialize/Feldera — this is the embeddable delta algebra, not a server.
- Want CRDT convergence? `automerge`/`yrs`; sibling `escrow-crdt` for invariant-preserving merge. IVM is about derived views, not replicas.
- Want SQL? No parser here, by design.

## What it goes with

`reactive-cells` (notebook dataflow is IVM over cells), `labeled-array`, `escrow-crdt`, quilt incremental computation.

## Honest limitations

Rows are `(i64, i64)`; operators are join/group-by/filter-project (no outer joins, no distinct, no recursion/fixpoints — the hard part of real IVM, stated). Bags allow negative intermediate multiplicities. `rows_examined` is the honest work receipt: delta maintenance is not free when join fan-out is large.

## Proving ground (measured, not claimed)

50,000 random insert/delete deltas (200 keys): join_rows=340579 group_rows=200 rows_examined=1045674 join_verify=true groupby_verify=true, identical Thor/ProArt. Fuzz test: 20,000 deltas with verify every 1,000. Bug caught by fuzz: pruning zero-count groups lost the running sum when deletes preceded inserts — fixed, regression-pinned.

Reproduce: `cargo run --release --example proving`. Numbers above are
from that command on Thor (aarch64) and ProArt (x86_64), 2026-12-27;
checksums identical across architectures where printed.

## Help improve it

The limitations list is the roadmap, in order. Issues/PRs welcome —
especially a failing case for the contract in `CONTRACT.md`: a
counterexample is worth more than a feature. If you build on this,
the synergy notes in SuperInstance/synergy-brainstorming record how
it composes with the certificates-and-honesty family.

## License

MIT. Not yet on crates.io at first push; the publish sequencer owns
registry publication and the manifest version will match the
registry when it lands.
