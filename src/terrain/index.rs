//! Conservative broad phase for immutable scenery. Avian still owns collision.
//! Use the original lot tests for the final decision, including at cell seams.
use super::*;

const WIDTH: usize = 28;
const DEPTH: usize = 30;
fn cell(p: Vec2) -> (usize, usize) {
    let tile = (p + vec2(112., 0.)) * 0.125;
    (
        (tile.x as usize).min(WIDTH - 1),
        (tile.y as usize).min(DEPTH - 1),
    )
}

pub(super) struct Index(Vec<Vec<usize>>);
impl Index {
    pub(super) fn new(lots: &[Lot]) -> Self {
        let mut cells = vec![vec![]; WIDTH * DEPTH];
        for (id, lot) in lots.iter().enumerate() {
            // Index by the largest clearance used by Region::open, rounded
            // outwards so a shot exactly on the seam retains both sides.
            let half = lot.size * 0.5 + Vec2::splat(0.501);
            let (x0, z0) = cell(lot.center - half);
            let (x1, z1) = cell(lot.center + half);
            for z in z0..=z1 {
                for x in x0..=x1 {
                    cells[z * WIDTH + x].push(id);
                }
            }
        }
        Self(cells)
    }
}

impl Geometry {
    pub(super) fn occupied(&self, p: Vec2, on_ground: bool) -> bool {
        let (x, z) = cell(p);
        self.index.0[z * WIDTH + x].iter().any(|&i| {
            let lot = &self.lots[i];
            (on_ground || !lot.raised_path()) && lot.contains(p, 0.5)
        })
    }
    pub(super) fn blocked(&self, from: Vec2, to: Vec2, raised: bool) -> bool {
        let hit = |lot: &Lot| !(raised && lot.raised_path()) && lot.blocks_shot(from, to);
        let (x0, z0) = cell(from.min(to));
        let (x1, z1) = cell(from.max(to));
        // A long diagonal can cover the whole map. Keep that rare case
        // linear in the number of lots instead of revisiting large objects.
        if (x1 - x0 + 1) * (z1 - z0 + 1) > 24 || !from.is_finite() || !to.is_finite() {
            return self.lots.iter().any(hit);
        }
        (z0..=z1).any(|z| {
            self.index.0[z * WIDTH + x0..=z * WIDTH + x1]
                .iter()
                .flatten()
                .any(|&i| hit(&self.lots[i]))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(r: Region, from: Vec2, to: Vec2, index: bool) -> (bool, bool, bool) {
        let g = r.geometry();
        let raised = perch(r, from) || perch(r, to);
        if index {
            return (
                g.occupied(from, false),
                g.occupied(from, true),
                g.blocked(from, to, raised),
            );
        }
        (
            g.lots
                .iter()
                .any(|p| !p.raised_path() && p.contains(from, 0.5)),
            g.lots.iter().any(|p| p.contains(from, 0.5)),
            g.lots
                .iter()
                .any(|p| !(raised && p.raised_path()) && p.blocks_shot(from, to)),
        )
    }

    #[test]
    fn index_matches_full_scans_on_edges_ramps_islands_and_long_shots() {
        for r in Region::ALL {
            let check = |a, b| {
                assert_eq!(
                    sample(r, a, b, true),
                    sample(r, a, b, false),
                    "{r:?} {a:?} {b:?}"
                )
            };
            for lot in r.lots() {
                let corner = lot.center + lot.size * 0.5;
                check(corner + Vec2::splat(0.5), corner);
                check(corner - Vec2::X * 9., corner + Vec2::X * 9.);
                check(corner + Vec2::Y * 9., corner - Vec2::Y * 9.);
            }
            for i in -14..15 {
                for j in -1..32 {
                    let p = vec2(i as f32 * 8., j as f32 * 8.);
                    check(p, p);
                    check(p, p + vec2(8.8, -6.7));
                    check(p, vec2(-90., 226.));
                }
            }
        }
    }

    #[test]
    #[ignore = "Local scenery query costs only, not frame time or active capacity"]
    fn query_cost() {
        use std::{hint::black_box, time::Instant};
        let mut count = None;
        for index in [false, true, true, false] {
            let start = Instant::now();
            let mut hits = 0;
            for r in Region::ALL {
                for i in 0..10000 {
                    let from = vec2(
                        (i * 277 % 2071) as f32 * 0.1 - 103.,
                        (i * 193 % 2390) as f32 * 0.1,
                    );
                    let (a, b, c) = sample(r, black_box(from), from + vec2(6.4, -4.2), index);
                    hits += a as usize + b as usize + c as usize;
                }
            }
            eprintln!(
                "indexed={index} queries=360000 hits={hits} elapsed_us={}",
                start.elapsed().as_micros()
            );
            assert_eq!(*count.get_or_insert(hits), hits);
        }
    }
}
