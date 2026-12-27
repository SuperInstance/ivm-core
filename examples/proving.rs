use ivm_core::*;
fn main() {
    let mut rng = Rng(999);
    let mut j = JoinView::new();
    let mut g = GroupByView::new();
    let mut live: Vec<(bool, i64, i64)> = Vec::new();
    for _ in 0..50_000 {
        if !live.is_empty() && rng.below(3) == 0 {
            let idx = rng.below(live.len() as u64) as usize;
            let (left, k, v) = live.swap_remove(idx);
            let d = Delta::delete(k, v);
            if left {
                j.apply_left(d)
            } else {
                j.apply_right(d)
            }
            g.apply(d);
        } else {
            let left = rng.below(2) == 0;
            let (k, v) = (rng.below(200) as i64, rng.below(1000) as i64);
            let d = Delta::insert(k, v);
            if left {
                j.apply_left(d)
            } else {
                j.apply_right(d)
            }
            g.apply(d);
            live.push((left, k, v));
        }
    }
    println!("deltas=50000 live_rows={} join_rows={} group_rows={} rows_examined={} join_verify={} groupby_verify={}", live.len(), j.view().len(), g.groups().len(), j.rows_examined, j.verify(), g.verify());
}
