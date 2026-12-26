//! Bottom HUD in the same design units as the main display. Keep the user's
//! preferred chat width separate from the width available in this window.
use super::*;
pub(crate) const DEFAULT_CHAT: f32 = 328.;
pub(crate) const MIN_CHAT: f32 = 274.;
const MAX_CHAT: f32 = 480.;
const MARGIN: f32 = 12.;
const GAP: f32 = 10.;
const PITCH: f32 = 49.;
pub(crate) struct Bottom {
    pub width: f32,
    pub height: f32,
    pub unit: f32,
    pub chat: f32,
    pub chat_bottom: f32,
    pub bar_center: f32,
    pub bar_scale: f32,
    columns: usize,
}
impl Bottom {
    pub fn new(view: Vec2, preferred: Option<f32>) -> Self {
        let unit = scale(view).max(0.001);
        let size = view / unit;
        let online = preferred.is_some();
        let columns = if size.x >= 1430. { 6 } else { 3 };
        let chat = preferred
            .unwrap_or(DEFAULT_CHAT)
            .clamp(MIN_CHAT, MAX_CHAT.min(size.x * 0.36).max(MIN_CHAT));
        // A widened log docks above the actions before the key badges
        // become illegible. Never erase the user's preferred width.
        let reserve = columns as f32 * PITCH - 3. + 2. * (MARGIN + GAP);
        let stacked =
            size.x < 1110. || size.x - reserve - chat < 0.74 * f32::from(bar::bar_width());
        let left = if online && !stacked {
            MARGIN + chat + GAP
        } else {
            MARGIN
        };
        let right = size.x
            - MARGIN
            - if online {
                columns as f32 * PITCH - 3. + GAP
            } else {
                0.
            };
        let bar_scale = ((right - left) / bar::bar_width() as f32).clamp(0., 1.);
        Self {
            width: size.x,
            height: size.y,
            unit,
            chat,
            chat_bottom: if stacked { 166. } else { 8. },
            bar_center: (left + right) * 0.5,
            bar_scale,
            columns,
        }
    }
    pub fn tile(&self, i: usize) -> (f32, f32) {
        (
            self.width - MARGIN + 3. - (self.columns - i % self.columns) as f32 * PITCH,
            self.height - 70. - ((5 - i) / self.columns) as f32 * 65.,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn online_hud_fits_at_both_chat_limits() {
        for (w, h) in [
            (360., 640.),
            (640., 360.),
            (800., 600.),
            (1024., 768.),
            (1110., 648.),
            (1152., 648.),
            (1429., 648.),
            (1430., 648.),
            (1512., 648.),
            (1920., 1080.),
            (3440., 1440.),
            (3840., 2160.),
        ] {
            for requested in [0., DEFAULT_CHAT, 900.] {
                let b = Bottom::new(vec2(w, h), Some(requested));
                let half = bar::bar_width() as f32 * b.bar_scale / 2.;
                assert!(b.bar_scale >= 0.739 && b.bar_scale <= 1.);
                assert!(b.bar_center - half >= MARGIN - 0.1);
                assert!(
                    b.chat_bottom >= 160. || b.bar_center - half >= MARGIN + b.chat + GAP - 0.1
                );
                assert!((MIN_CHAT..=MAX_CHAT).contains(&b.chat));
                for i in 0..6 {
                    let (x, y) = b.tile(i);
                    assert!(x > b.bar_center + half && x + 46. <= b.width && y + 62. <= b.height);
                }
                assert!((b.tile(5).0 + 46. + MARGIN - b.width).abs() < 0.1);
                assert!((b.tile(5).1 + 62. + 8. - b.height).abs() < 0.1);
            }
        }
    }
}
