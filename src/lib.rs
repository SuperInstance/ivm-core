//! Incremental view maintenance (IVM): keep a derived view up to date
//! by applying *deltas* (signed row multiplicities) instead of
//! recomputing from scratch — the engine inside differential
//! dataflow / Materialize / Feldera, reduced to its checkable core.
//!
//! Rows are `(key, value)` pairs with integer multiplicities: insert
//! is `+1`, delete is `-1`, a bag is a map. The operators here —
//! filter/project, equi-join, group-by sum — each maintain their view
//! under deltas. The certificate is [`JoinView::verify`] /
//! [`GroupByView::verify`]: the incrementally maintained view equals
//! a from-scratch recompute, exactly, after any delta sequence.
//!
//! ```
//! use ivm_core::{Delta, JoinView};
//! let mut v = JoinView::new();
//! v.apply_left(Delta::insert(1, 10));
//! v.apply_right(Delta::insert(1, 100));
//! assert_eq!(v.view().get(&(1, 10, 100)), Some(&1));
//! assert!(v.verify());
//! ```

use std::collections::BTreeMap;

/// A signed multiplicity change to one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delta {
    pub key: i64,
    pub value: i64,
    pub diff: i64,
}
impl Delta {
    pub fn insert(key: i64, value: i64) -> Self {
        Delta {
            key,
            value,
            diff: 1,
        }
    }
    pub fn delete(key: i64, value: i64) -> Self {
        Delta {
            key,
            value,
            diff: -1,
        }
    }
    pub fn of(key: i64, value: i64, diff: i64) -> Self {
        Delta { key, value, diff }
    }
}

/// A bag of `(key, value)` rows: multiplicity map, zeros pruned.
pub type Bag = BTreeMap<(i64, i64), i64>;

fn add<K: Ord + Copy>(bag: &mut BTreeMap<K, i64>, row: K, diff: i64) {
    if diff == 0 {
        return;
    }
    let e = bag.entry(row).or_insert(0);
    *e += diff;
    if *e == 0 {
        bag.remove(&row);
    }
}

/// Equi-join view on `key`: view rows are `(key, left_value, right_value)`.
///
/// Delta rule (the whole subject in one line):
/// `Δ(L ⋈ R) = ΔL ⋈ R  +  L ⋈ ΔR`, applied with the *pre-update*
/// other side, then the base bag is updated. Getting the order wrong
/// double-counts when both sides change; the tests pin it.
#[derive(Default)]
pub struct JoinView {
    left: Bag,
    right: Bag,
    view: BTreeMap<(i64, i64, i64), i64>,
    /// Rows of the other side examined, total — the work receipt.
    pub rows_examined: u64,
}

impl JoinView {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn view(&self) -> &BTreeMap<(i64, i64, i64), i64> {
        &self.view
    }
    pub fn apply_left(&mut self, d: Delta) {
        for ((k, rv), &m) in self.right.range((d.key, i64::MIN)..=(d.key, i64::MAX)) {
            debug_assert_eq!(*k, d.key);
            self.rows_examined += 1;
            add(&mut self.view, (d.key, d.value, *rv), d.diff * m);
        }
        add(&mut self.left, (d.key, d.value), d.diff);
    }
    pub fn apply_right(&mut self, d: Delta) {
        for ((k, lv), &m) in self.left.range((d.key, i64::MIN)..=(d.key, i64::MAX)) {
            debug_assert_eq!(*k, d.key);
            self.rows_examined += 1;
            add(&mut self.view, (d.key, *lv, d.value), d.diff * m);
        }
        add(&mut self.right, (d.key, d.value), d.diff);
    }
    /// From-scratch recompute; the ground truth the view must equal.
    pub fn recompute(&self) -> BTreeMap<(i64, i64, i64), i64> {
        let mut out = BTreeMap::new();
        for ((k, lv), &lm) in &self.left {
            for ((_, rv), &rm) in self.right.range((*k, i64::MIN)..=(*k, i64::MAX)) {
                add(&mut out, (*k, *lv, *rv), lm * rm);
            }
        }
        out
    }
    /// Certificate: incremental view == recompute, exactly.
    pub fn verify(&self) -> bool {
        self.view == self.recompute()
    }
}

/// Group-by view: per key, `(count, sum of values)` under deltas.
/// A group whose count returns to zero disappears (no ghost groups).
#[derive(Default)]
pub struct GroupByView {
    base: Bag,
    groups: BTreeMap<i64, (i64, i64)>,
}

impl GroupByView {
    pub fn new() -> Self {
        Self::default()
    }
    /// Live groups (count != 0). Internal zero-count groups are kept:
    /// pruning them would lose the running sum when deletes precede
    /// inserts (negative intermediate multiplicities) — a bug the
    /// fuzz test caught; see docs/PROVING-GROUND.md.
    pub fn groups(&self) -> BTreeMap<i64, (i64, i64)> {
        self.groups
            .iter()
            .filter(|(_, (c, _))| *c != 0)
            .map(|(k, v)| (*k, *v))
            .collect()
    }
    pub fn apply(&mut self, d: Delta) {
        add(&mut self.base, (d.key, d.value), d.diff);
        let e = self.groups.entry(d.key).or_insert((0, 0));
        e.0 += d.diff;
        e.1 += d.diff * d.value;
        if *e == (0, 0) {
            self.groups.remove(&d.key);
        }
    }
    pub fn recompute(&self) -> BTreeMap<i64, (i64, i64)> {
        let mut out: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
        for ((k, v), &m) in &self.base {
            let e = out.entry(*k).or_insert((0, 0));
            e.0 += m;
            e.1 += m * v;
        }
        out.retain(|_, v| *v != (0, 0));
        out
    }
    pub fn verify(&self) -> bool {
        self.groups == self.recompute()
    }
}

/// Filter + project as a delta transformer: keeps rows with
/// `value >= min_value`, emits `(key, value * scale)`.
pub fn filter_project(d: Delta, min_value: i64, scale: i64) -> Option<Delta> {
    if d.value >= min_value {
        Some(Delta::of(d.key, d.value * scale, d.diff))
    } else {
        None
    }
}

/// Deterministic splitmix64 stream for tests and proving grounds.
pub struct Rng(pub u64);
impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_insert_delete_roundtrip() {
        let mut v = JoinView::new();
        v.apply_left(Delta::insert(1, 10));
        v.apply_right(Delta::insert(1, 100));
        v.apply_right(Delta::insert(1, 200));
        assert_eq!(v.view().len(), 2);
        v.apply_left(Delta::delete(1, 10));
        assert!(v.view().is_empty());
        assert!(v.verify());
    }

    #[test]
    fn multiplicities_multiply() {
        let mut v = JoinView::new();
        v.apply_left(Delta::of(1, 10, 3));
        v.apply_right(Delta::of(1, 100, 2));
        assert_eq!(v.view()[&(1, 10, 100)], 6);
        assert!(v.verify());
    }

    #[test]
    fn fuzz_join_and_groupby_equal_recompute() {
        let mut rng = Rng(12345);
        let mut j = JoinView::new();
        let mut g = GroupByView::new();
        for step in 0..20_000 {
            let d = Delta::of(
                rng.below(20) as i64,
                rng.below(50) as i64,
                if rng.below(3) == 0 { -1 } else { 1 },
            );
            if rng.below(2) == 0 {
                j.apply_left(d);
            } else {
                j.apply_right(d);
            }
            g.apply(d);
            if step % 1000 == 999 {
                assert!(j.verify(), "join diverged at {step}");
                assert!(g.verify(), "groupby diverged at {step}");
            }
        }
        assert!(j.verify() && g.verify());
    }

    #[test]
    fn group_disappears_at_zero() {
        let mut g = GroupByView::new();
        g.apply(Delta::insert(7, 5));
        g.apply(Delta::delete(7, 5));
        assert!(g.groups().is_empty());
        assert!(g.verify());
    }

    #[test]
    fn filter_project_drops_and_scales() {
        assert_eq!(filter_project(Delta::insert(1, 3), 5, 10), None);
        assert_eq!(
            filter_project(Delta::insert(1, 7), 5, 10),
            Some(Delta::insert(1, 70))
        );
    }
}
