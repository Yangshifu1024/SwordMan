//! A shop and a conversation use the same portrait, quotation and controls.
//! No transaction is performed here. Pointer targets forward to Dialogue::input.
mod portrait;
use super::paper::*;
use crate::{
    inventory::Item,
    quests::Npc,
    save::Profile,
    services::{Controls, Dialogue, Icon, Line, Offer, Screen, Tone},
};
use bevy::prelude::*;

const LEFT: f32 = 310.;
const W: f32 = 526.;

pub(super) fn art(npc: Npc, city: crate::scene::City) -> Image {
    portrait::draw(npc, city)
}

pub(super) fn render(ui: &mut Canvas, d: &Dialogue, p: &Profile, status: &str, failed: bool) {
    let place = match d.npc {
        Npc::Driver => "茶马古道",
        Npc::Boatman if d.site() == "白芦渡" => "归帆埠往返",
        _ => p.city.name(),
    };
    ui.title(
        if p.city == crate::scene::City::Qingmo {
            d.site()
        } else {
            d.npc.at(p.city).1
        },
        place,
    );
    let coins = p.bag.gold.to_string();
    let amount_w = 27. + 10. * coins.len() as f32;
    let coin = 800. - amount_w;
    ui.right(
        [coin - 275., 21., 240., 34.],
        16.,
        PAPER,
        format!("{}   Lv.{}", p.name, p.progress.level),
    );
    ui.rect(coin - 18., 28., 1., 19., LINE);
    ui.item(coin, 23., 28., Item::Gold);
    ui.right(
        [coin + 33., 21., amount_w, 34.],
        16.,
        GOLD,
        format!("{coins} 金"),
    );

    let npc = d.npc;
    ui.image(28., 84., 256., 270., ui.portrait(npc, p.city));
    ui.gradient([28., 310., 256., 45.], DARK.with_alpha(0.), DARK, true);
    ui.rect(28., 354., 256., 70., DARK);
    ui.frame(28., 84., 256., 340., LINE);
    ui.rect(48., 367., 54., 1., GOLD);
    ui.diamond(102., 367., 4., GOLD);
    ui.text(47., 376., 24., PAPER, npc.at(p.city).0);
    ui.right(
        [145., 372., 120., 35.],
        15.,
        JADE,
        format!("Lv.{}", npc.level_at(p.city)),
    );
    let ribbon_h = npc.at(p.city).2.chars().count() as f32 * 20. + 20.;
    ui.rect(44., 84., 30., ribbon_h, Color::srgb_u8(146, 56, 39));
    ui.frame(47., 84., 24., ribbon_h - 3., GOLD.with_alpha(0.62));
    for (i, c) in npc.at(p.city).2.chars().enumerate() {
        ui.center(
            [44., 93. + 20. * i as f32, 30., 20.],
            15.,
            PAPER,
            c.to_string(),
        );
    }
    ui.diamond(59., 84. + ribbon_h, 5., GOLD);

    let caption = match d.screen(p) {
        Screen::Options { rows, selected } => {
            ui.text(LEFT + 2., 86., 19., PAPER, d.greeting(p));
            ui.gradient([LEFT, 117., W, 1.], GOLD, LINE, false);
            // A clerk can offer several cities, local gates and a hand-in.
            // Keep every pointer target above the status strip at y = 374.
            let step = (240. / rows.len().max(1) as f32).min(59.);
            for (i, line) in rows.iter().enumerate() {
                let y = 130. + step * i as f32;
                let h = step - if step < 40. { 3. } else { 7. };
                row(ui, line, y, h, Some(i == selected));
                ui.hit(LEFT, y, W, h, Action::Option(i));
            }
            ui.key(30., 456., 50., "↑  ↓");
            ui.text(91., 458., 15., MUTED, "选择");
            "查看"
        }
        Screen::Details(offer) => detail(ui, offer),
    };
    if !status.is_empty() {
        let color = if failed { RED } else { JADE };
        ui.rect(LEFT, 374., W, 50., color.with_alpha(0.075));
        ui.rect(LEFT, 374., 2., 50., color);
        let lines: Vec<_> = status.lines().collect();
        let n = lines.len().min(3);
        let step = if n > 2 { 17. } else { 21. };
        for (i, line) in lines.iter().take(n).enumerate() {
            // Leave a margin even for error messages from the local filesystem.
            let label = notice_line(line);
            ui.center(
                [
                    LEFT + 8.,
                    399. - step * n as f32 * 0.5 + step * i as f32,
                    W - 16.,
                    step,
                ],
                14.,
                if i == 0 || failed { color } else { GOLD },
                label,
            );
        }
    }
    ui.primary(554., 448., 158., &format!("Enter    {caption}"));
    ui.close();
}

// A level-up can contain many narrow digits, spaces and Latin letters.
// Reserve a little room for an ellipsis on long filesystem errors.
fn notice_line(line: &str) -> String {
    let mut width = 0;
    for (i, ch) in line.char_indices() {
        width += match ch {
            ' ' => 4,
            '0'..='9' => 9,
            c if c.is_ascii() => 11,
            _ => 14,
        };
        if width > 490 {
            return format!("{}…", &line[..i]);
        }
    }
    line.to_owned()
}

fn color(tone: Tone) -> Color {
    match tone {
        Tone::Gold => GOLD,
        Tone::Jade => JADE,
        Tone::Paper => PAPER,
        Tone::Alert => RED,
        Tone::Muted => MUTED,
    }
}

fn row(ui: &mut Canvas, line: &Line, y: f32, h: f32, selected: Option<bool>) {
    let active = selected == Some(true);
    let mid = y + h * 0.5;
    if active {
        ui.gradient([LEFT, y, W, h], ACTIVE, Color::srgb_u8(22, 65, 69), false);
        ui.frame(LEFT, y, W, h, JADE.with_alpha(0.62));
        ui.rect(LEFT, y, 3., h, GOLD);
    } else if selected.is_some() {
        ui.rect(LEFT, y, W, h, PANEL);
    } else {
        ui.rect(LEFT, y + h - 1., W, 1., LINE.with_alpha(0.55));
    }
    let mut x = LEFT + 16.;
    if selected.is_some() {
        ui.diamond(
            x + 6.,
            mid,
            if active { 9. } else { 6. },
            if active { GOLD } else { LINE },
        );
        if active {
            ui.diamond(x + 6., mid, 4., DARK);
        }
        x += 24.;
    }
    if let Some(icon) = line.icon {
        let y = mid - 13.;
        match icon {
            Icon::Item(item) => ui.item(x, y, 26., item),
            Icon::Seal(product) => ui.image(x, y, 26., 26., ui.seal(product)),
            Icon::Pack => ui.image(x, y, 26., 26., ui.icons.0[&None].clone()),
        }
        x += 35.;
    }
    let font = if active { 18. } else { 16. };
    // A single quote can contain the full u64 balance or a compound reward.
    let span = (LEFT + W - x - 36. - line.label.chars().count() as f32 * font).max(1.);
    let units: f32 = line
        .value
        .chars()
        .map(|c| if c.is_ascii() { 0.62 } else { 1. })
        .sum();
    let value_size = (span / units.max(1.)).clamp(13., 16.);
    ui.text(
        x,
        mid - font * 0.62,
        font,
        if selected.is_some() { PAPER } else { MUTED },
        &line.label,
    );
    ui.right(
        [LEFT + 60., y, W - 78., h],
        value_size,
        color(line.tone),
        &line.value,
    );
}

fn supply_row(ui: &mut Canvas, line: &Line, i: usize, y: f32, h: f32, active: bool) {
    let (Some(Icon::Item(item)), Some((count, stock))) = (line.icon, line.sale) else {
        return;
    };
    let enabled = line.tone != Tone::Muted;
    let highlight = if enabled { JADE } else { LINE };
    ui.rect(LEFT, y, W, h, if active && enabled { ACTIVE } else { INK });
    if active {
        ui.rect(LEFT, y, 3., h, highlight);
    }
    ui.item(LEFT + 7., y + (h - 22.) / 2., 22., item);
    ui.text(LEFT + 36., y + 4., 15., color(line.tone), &line.label);
    ui.right(
        [LEFT + 160., y, 80., h],
        14.,
        if enabled { GOLD } else { MUTED },
        &line.value,
    );

    let x = LEFT + 252.;
    ui.rect(x, y + 1., 65., h - 2., DARK);
    if active && enabled {
        ui.frame(x, y + 1., 65., h - 2., JADE);
    }
    ui.center([x, y, 65., h], 16., color(line.tone), count.to_string());
    if enabled {
        ui.hit(LEFT, y, 317., h, Action::Supply(i, None));
    }
    for (offset, width, label, key, usable) in [
        (321., 30., "－", KeyCode::ArrowLeft, count > 0),
        (355., 30., "＋", KeyCode::ArrowRight, count < stock),
        (390., 64., "全部", KeyCode::End, count < stock),
        (458., 64., "清零", KeyCode::Home, count > 0),
    ] {
        let x = LEFT + offset;
        let usable = enabled && usable;
        ui.rect(x, y + 1., width, h - 2., if usable { PANEL } else { DARK });
        ui.center(
            [x, y, width, h],
            15.,
            if usable { JADE } else { LINE },
            label,
        );
        if usable {
            ui.hit(x, y, width, h, Action::Supply(i, Some(key)));
        }
    }
}

fn detail(ui: &mut Canvas, offer: Offer) -> &'static str {
    let quote = offer.quote;
    let mut y = 132.;
    ui.text(LEFT, 85., 21., PAPER, &offer.title.label);
    ui.right(
        [LEFT + 250., 84., W - 252., 32.],
        16.,
        color(offer.title.tone),
        &offer.title.value,
    );
    ui.rect(LEFT, 122., W, 1., LINE);
    let mut selling = None;
    let mut supplies = None;
    let caption = match offer.controls {
        Controls::Read => "返回",
        Controls::Confirm(caption) => caption,
        Controls::Supplies { row } => {
            supplies = Some(row);
            ui.text(
                30.,
                458.,
                15.,
                MUTED,
                "↑ ↓ 选行    ← → 加减 1    Shift 加减 10    数字键输入数量",
            );
            "确认出售"
        }
        Controls::Sell { row } => {
            selling = Some(row);
            ui.key(30., 456., 49., "↑  ↓");
            ui.text(92., 458., 15., MUTED, "选行");
            ui.key(153., 456., 49., "← →");
            ui.text(215., 458., 15., MUTED, "出售或保留");
            "出售"
        }
        Controls::Buy { quantity, quick } => {
            ui.key(30., 456., 49., "← →");
            ui.text(92., 458., 15., MUTED, "调整数量");
            if let Some(key) = quick {
                let width = (key.chars().count() as f32 * 8. + 20.).clamp(32., 208.);
                ui.key(197., 456., width, key);
                ui.text(207. + width, 458., 15., PAPER, "设为快捷药");
                ui.hit(189., 448., width + 114., 38., Action::Quick);
            }
            ui.text(LEFT + 16., y + 7., 16., MUTED, "购买数量");
            for (i, label) in ["1 份", "10 份", "最大"].iter().enumerate() {
                let x = LEFT + 174. + 118. * i as f32;
                let chosen = i == quantity;
                ui.rect(x, y, 108., 34., if chosen { ACTIVE } else { PANEL });
                if chosen {
                    ui.frame(x, y, 108., 34., JADE);
                }
                let text = if i == 2 && chosen {
                    format!("最大 {} 份", quote.quantity)
                } else {
                    (*label).into()
                };
                ui.center(
                    [x, y, 108., 34.],
                    15.,
                    if chosen { PAPER } else { MUTED },
                    text,
                );
                ui.hit(x, y, 108., 34., Action::Adjust(i));
            }
            y += 43.;
            "确认购买"
        }
    };
    // The last 50 units below y=374 are reserved for a persistent error or
    // level-up notice. A stale quote still needs to display its revised terms.
    let note_room = if quote.note.is_empty() { 0. } else { 30. };
    let step = ((370. - y - note_room) / quote.rows.len().max(1) as f32).min(45.);
    for (i, line) in quote.rows.iter().enumerate() {
        if let Some(focus) = supplies
            && line.sale.is_some()
        {
            supply_row(ui, line, i, y, step - 3., i == focus);
            y += step;
            continue;
        }
        let select = selling
            .filter(|_| matches!(line.icon, Some(Icon::Item(_))))
            .map(|r| r == i);
        row(ui, line, y, step - 3., select);
        if select.is_some() {
            ui.hit(LEFT, y, W, step - 3., Action::Adjust(i));
        }
        y += step;
    }
    if !quote.note.is_empty() {
        let talk = quote.rows.is_empty();
        if talk {
            ui.rect(
                LEFT + 1.,
                y + 22.,
                2.,
                35. * quote.note.lines().count() as f32,
                GOLD,
            );
            for line in quote.note.lines() {
                ui.text(LEFT + 16., y + 27., 18., PAPER, line);
                y += 35.;
            }
        } else {
            let alert = quote.rows.iter().any(|line| line.tone == Tone::Alert);
            let color = if alert { RED } else { JADE };
            ui.gradient([LEFT, y + 3., W, 27.], color.with_alpha(0.12), INK, false);
            ui.diamond(LEFT + 15., y + 16., 6., color);
            ui.text(LEFT + 30., y + 7., 15., PAPER, &quote.note);
        }
    }
    caption
}
