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
mod tests;
