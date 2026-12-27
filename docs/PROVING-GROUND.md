# Proving ground — ivm-core

50,000 random insert/delete deltas (200 keys): join_rows=340579 group_rows=200 rows_examined=1045674 join_verify=true groupby_verify=true, identical Thor/ProArt. Fuzz test: 20,000 deltas with verify every 1,000. Bug caught by fuzz: pruning zero-count groups lost the running sum when deletes preceded inserts — fixed, regression-pinned.

Method: `cargo run --release --example proving` on Thor
(aarch64, cargo 1.100) and ProArt (x86_64), 2026-12-27, plus
`cargo test` (unit + doctest), `cargo clippy --all-targets --
-D warnings`, `cargo fmt --check`. Deterministic seeds throughout;
no wall-clock or network input, so numbers reproduce exactly.
