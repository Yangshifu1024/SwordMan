use super::*;

impl Run {
    /// Waypoints only. The harness still has to walk, interact and win combat.
    pub(crate) fn objective(&self, t: Trial, p: Vec2, routes: u8) -> Option<Vec2> {
        if !self.exploring() {
            return None;
        }
        Some(match t {
            Ink if self.stage != 3 => LAMPS[usize::from(self.stage & 1 != 0)],
            Ink if p.y > 3. && (p.x.abs() > 0.6 || self.tide() || self.tick % 420 > 320) => {
                vec2(0., 5.)
            }
            Ink => vec2(0., -5.),
            Flood => GATES[self.stage as usize],
            Snow => self.flag(),
            Sword => self.seal(),
            Wind => CAMPS[(0..3).find(|&i| routes & (1 << i) == 0).unwrap_or(0)],
            Tower => return None,
        })
    }
}
