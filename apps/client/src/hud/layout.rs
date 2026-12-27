//! Bottom HUD in the same design units as the main display. Keep the user's
//! preferred chat width separate from the width available in this window.
use super::*;
pub(crate) const DEFAULT_CHAT: f32 = 328.;
pub(crate) const MIN_CHAT: f32 = 274.;
const MAX_CHAT: f32 = 480.;
pub(crate) const MARGIN: f32 = 12.;
const GAP: f32 = 16.;
// 动作条上方为交互提示和聊天框间距留出一行。
const PROMPT_SPACE: f32 = 44.;
// 单机八个入口一排。联网时两排七列，地图和交互常驻最右列。
pub(crate) const TILE: f32 = 42.;
pub(crate) const TILE_HEIGHT: f32 = 44.;
pub(crate) const GUTTER: f32 = 3.;
pub(crate) const PAD: f32 = 4.;
pub(crate) const fn dock_width(online: bool) -> f32 {
    let columns = if online { 7. } else { 8. };
    columns * (TILE + GUTTER) - GUTTER + 2. * PAD
}
pub(crate) const BASE: f32 = 8.;
pub(crate) const fn dock_height(online: bool) -> f32 {
    2. * PAD + TILE_HEIGHT + if online { TILE_HEIGHT + GUTTER } else { 0. }
}

pub(crate) struct Bottom {
    pub width: f32,
    pub height: f32,
    pub unit: f32,
    pub chat: f32,
    pub chat_bottom: f32,
    pub bar_center: f32,
    pub bar_scale: f32,
}
impl Bottom {
    pub fn new(view: Vec2, preferred: Option<f32>) -> Self {
        let unit = scale(view).max(0.001);
        let size = view / unit;
        let online = preferred.is_some();
        let chat = preferred
            .unwrap_or(DEFAULT_CHAT)
            .clamp(MIN_CHAT, MAX_CHAT.min(size.x * 0.36).max(MIN_CHAT));
        // A widened log docks above the actions before the key badges
        // become illegible. Never erase the user's preferred width.
        let dock = dock_width(online);
        let reserve = dock + 2. * (MARGIN + GAP);
        let stacked =
            size.x < 1110. || size.x - reserve - chat < 0.74 * f32::from(bar::bar_width());
        let left = if online && !stacked {
            MARGIN + chat + GAP
        } else {
            MARGIN
        };
        let right = size.x - MARGIN - dock - GAP;
        let available = (right - left).min(688.);
        let bar_scale = (available / f32::from(bar::bar_width())).clamp(0., 1.);
        let center = if !online || stacked {
            (size.x * 0.5).min(right - available * 0.5)
        } else {
            (left + right) * 0.5
        };
        Self {
            width: size.x,
            height: size.y,
            unit,
            chat,
            chat_bottom: if stacked {
                BASE + f32::from(bar::ACTION_HEIGHT) * bar_scale + PROMPT_SPACE
            } else {
                BASE
            },
            bar_center: center,
            bar_scale,
        }
    }
    pub fn tile(&self, i: usize) -> (f32, f32) {
        (
            self.width - MARGIN - dock_width(true) + PAD + i as f32 * (TILE + GUTTER),
            self.height - BASE - PAD - TILE_HEIGHT,
        )
    }
}

#[cfg(test)]
mod tests;
