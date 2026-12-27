//! Mutable broad phase for one ordered enemy sweep. Hash collisions only
//! increase the number of exact distance tests. No neighbour limit.
use super::Demon;
use bevy::prelude::*;

#[cfg(test)]
mod tests;

const RADIUS: f32 = 1.56;
const DIRECT: usize = 48;
const END: usize = usize::MAX;

#[derive(Clone, Copy)]
struct Links {
    prev: usize,
    next: usize,
}

#[derive(Default)]
pub(super) struct Neighbors {
    // A dead life has no slot in the grid. Keep mob indices unchanged.
    points: Vec<Vec3>,
    alive: Vec<bool>,
    side: usize,
    heads: Vec<usize>,
    links: Vec<Links>,
    contributions: Vec<(usize, Vec2)>,
}

// Two-metre cells are wider than the entire interaction radius. Each
// coordinate wraps independently into a power-of-two table. This also
// handles negative coordinates and disjoint scene origins without padding.
fn cell(side: usize, p: Vec3) -> usize {
    let x = (p.x * 0.5).floor() as i32 as usize;
    let z = (p.z * 0.5).floor() as i32 as usize;
    (z & (side - 1)) * side + (x & (side - 1))
}

// Preserve the previous arithmetic, including the coincident-point rule.
// A squared-distance rejection avoids normalizing out-of-range pairs.
#[inline]
fn contribution(p: Vec3, other: Vec3) -> Option<Vec2> {
    if (other.y - p.y).abs() > 1. {
        return None;
    }
    let v = (p - other).xz();
    let d2 = v.length_squared();
    if d2 == 0. || d2 > RADIUS * RADIUS {
        return None;
    }
    let d = d2.sqrt();
    let rcp = d.recip();
    let dir = if rcp.is_finite() && rcp > 0. {
        v * rcp
    } else {
        Vec2::ZERO
    };
    Some(dir * (RADIUS - d).max(0.) * 5.)
}

impl Neighbors {
    pub(super) fn rebuild(&mut self, mobs: &[Demon]) {
        self.points.clear();
        self.alive.clear();
        self.points.reserve(mobs.len());
        self.alive.reserve(mobs.len());
        for m in mobs {
            self.points.push(m.pos);
            self.alive.push(m.hp != 0);
        }
        let n = mobs.len();
        if n <= DIRECT {
            self.side = 0;
            return;
        }
        // One to four buckets per actor, reusing all buffers between ticks.
        self.side = 1 << n.next_power_of_two().trailing_zeros().div_ceil(2);
        self.heads.clear();
        self.heads.resize(self.side * self.side, END);
        self.links.resize(
            n,
            Links {
                prev: END,
                next: END,
            },
        );
        for i in (0..n).rev() {
            if self.alive[i] {
                self.insert(i, cell(self.side, self.points[i]));
            }
        }
    }

    fn insert(&mut self, i: usize, bucket: usize) {
        let head = self.heads[bucket];
        self.links[i] = Links {
            prev: END,
            next: head,
        };
        if head != END {
            self.links[head].prev = i;
        }
        self.heads[bucket] = i;
    }

    pub(super) fn moved(&mut self, i: usize, p: Vec3) {
        // Later enemies must see the new height and exact XZ even when the
        // collision sweep ended in the same bucket.
        debug_assert!(self.alive[i]);
        let old = std::mem::replace(&mut self.points[i], p);
        if self.side == 0 {
            return;
        }
        let from = cell(self.side, old);
        let to = cell(self.side, p);
        if from == to {
            return;
        }
        let Links { prev, next } = self.links[i];
        if prev == END {
            self.heads[from] = next;
        } else {
            self.links[prev].next = next;
        }
        if next != END {
            self.links[next].prev = prev;
        }
        self.insert(i, to);
    }

    pub(super) fn force(&mut self, i: usize) -> Vec2 {
        debug_assert!(self.alive[i]);
        let p = self.points[i];
        let mut total = Vec2::ZERO;
        if self.side == 0 {
            for (&other, &ok) in self.points.iter().zip(&self.alive) {
                if ok && let Some(dv) = contribution(p, other) {
                    total += dv;
                }
            }
            return total;
        }
        let mask = self.side - 1;
        let center = cell(self.side, p);
        let x = center & mask;
        let z = center / self.side;
        self.contributions.clear();
        for row in [z.wrapping_sub(1), z, z + 1] {
            let start = (row & mask) * self.side;
            for column in [x.wrapping_sub(1), x, x + 1] {
                let mut j = self.heads[start + (column & mask)];
                while j != END {
                    if let Some(dv) = contribution(p, self.points[j]) {
                        self.contributions.push((j, dv));
                    }
                    j = self.links[j].next;
                }
            }
        }
        // Floating-point addition is order-sensitive. Bucket traversal and
        // relocation order must never decide which term gets added first.
        self.contributions.sort_unstable_by_key(|&(j, _)| j);
        for &(_, dv) in &self.contributions {
            total += dv;
        }
        total
    }
}
