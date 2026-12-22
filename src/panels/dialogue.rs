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

pub(super) fn art(npc: Npc) -> Image {
    portrait::draw(npc)
}

fn greeting(npc: Npc, p: &Profile) -> &'static str {
    use Npc::*;
    match npc {
        Inn => "炉上的茶还热着，少侠先歇歇脚？",
        Clerk => "旧道岔口多，容我替你在图上画一笔。",
        Keeper if p.quests.north_open() => "两桩事都查清了，过了北闸可要当心。",
        Keeper => "且慢！今早水尺又涨了三寸。",
        Coach => "手上要稳，脚下要活。来，咱们过两招。",
        Smith => "火候正好，且把你的剑拿来瞧瞧。",
        Granny => "又来瞧井水？来，先尝块新蒸的糕。",
        Ink => "一钱松烟，半盏清水。少侠可要留个印？",
        Herbalist => "药篓里还有几味新采的草药，少侠看看？",
        Trader => "药包、杂货都在这儿，买卖随你挑。",
        Boatman if p.quests.ferry_open() => "顺着水势走，这一程快得很。",
        Boatman => "河上雾重，昨夜竟漂来一条空船。",
        Driver if p.quests.rescued() => "多谢少侠相救！马还认得回城的路。",
        Driver => "轻声些，劫车的贼人还在近处。",
    }
}

pub(super) fn render(ui: &mut Canvas, d: &Dialogue, p: &Profile, status: &str, failed: bool) {
    let place = match d.npc {
        Npc::Driver => "茶马古道",
        Npc::Boatman if d.site() == "白芦渡" => "归帆埠往返",
        _ => "青墨镇",
    };
    ui.title(d.site(), place);
    let coins = p.bag.gold.to_string();
    let amount_w = 27. + 10. * coins.len() as f32;
    let coin = 800. - amount_w;
    ui.right(
        coin - 275.,
        21.,
        240.,
        34.,
        16.,
        PAPER,
        format!("{}   Lv.{}", p.name, p.progress.level),
    );
    ui.rect(coin - 18., 28., 1., 19., LINE);
    ui.item(coin, 23., 28., Item::Gold);
    ui.right(
        coin + 33.,
        21.,
        amount_w,
        34.,
        16.,
        GOLD,
        format!("{coins} 金"),
    );

    let npc = d.npc;
    ui.image(28., 84., 256., 270., ui.portrait(npc));
    ui.gradient(28., 310., 256., 45., DARK.with_alpha(0.), DARK, true);
    ui.rect(28., 354., 256., 70., DARK);
    ui.frame(28., 84., 256., 340., LINE);
    ui.rect(48., 367., 54., 1., GOLD);
    ui.diamond(102., 367., 4., GOLD);
    ui.text(47., 376., 24., PAPER, npc.name());
    ui.right(
        145.,
        372.,
        120.,
        35.,
        15.,
        JADE,
        format!("Lv.{}", npc.display_level()),
    );
    let ribbon_h = npc.role().chars().count() as f32 * 20. + 20.;
    ui.rect(44., 84., 30., ribbon_h, Color::srgb_u8(146, 56, 39));
    ui.frame(47., 84., 24., ribbon_h - 3., GOLD.with_alpha(0.62));
    for (i, c) in npc.role().chars().enumerate() {
        ui.center(
            44.,
            93. + 20. * i as f32,
            30.,
            20.,
            15.,
            PAPER,
            c.to_string(),
        );
    }
    ui.diamond(59., 84. + ribbon_h, 5., GOLD);

    let caption = match d.screen(p) {
        Screen::Options { rows, selected } => {
            ui.text(LEFT + 2., 86., 19., PAPER, greeting(npc, p));
            let step = if rows.len() == 5 { 49. } else { 59. };
            for (i, line) in rows.iter().enumerate() {
                let y = 130. + step * i as f32;
                let h = step - 7.;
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
                LEFT + 8.,
                399. - step * n as f32 * 0.5 + step * i as f32,
                W - 16.,
                step,
                14.,
                color,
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
        ui.gradient(LEFT, y, W, h, ACTIVE, Color::srgb_u8(22, 65, 69), false);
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
    ui.text(
        x,
        mid - font * 0.62,
        font,
        if selected.is_some() { PAPER } else { MUTED },
        &line.label,
    );
    ui.right(
        LEFT + 60.,
        y,
        W - 78.,
        h,
        16.,
        color(line.tone),
        &line.value,
    );
}

fn detail(ui: &mut Canvas, offer: Offer) -> &'static str {
    let quote = offer.quote;
    let mut y = 132.;
    ui.text(LEFT, 85., 21., PAPER, &offer.title.label);
    ui.right(
        LEFT + 250.,
        84.,
        W - 252.,
        32.,
        16.,
        color(offer.title.tone),
        &offer.title.value,
    );
    ui.rect(LEFT, 122., W, 1., LINE);
    let mut selling = None;
    let caption = match offer.controls {
        Controls::Read => "返回",
        Controls::Confirm(caption) => caption,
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
                    x,
                    y,
                    108.,
                    34.,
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
    let step = if y > 132. { 38. } else { 45. };
    for (i, line) in quote.rows.iter().enumerate() {
        let select = selling.filter(|_| i < Item::JUNK.len()).map(|r| r == i);
        row(ui, line, y, step - 3., select);
        if select.is_some() {
            ui.hit(LEFT, y, W, step - 3., Action::Adjust(i));
        }
        y += step;
    }
    if !quote.note.is_empty() {
        let talk = quote.rows.is_empty();
        y += if talk { 27. } else { 13. };
        for line in quote.note.lines() {
            ui.text(
                LEFT + 14.,
                y,
                if talk { 18. } else { 15. },
                if talk { PAPER } else { MUTED },
                line,
            );
            y += if talk { 35. } else { 22. };
        }
    }
    caption
}
