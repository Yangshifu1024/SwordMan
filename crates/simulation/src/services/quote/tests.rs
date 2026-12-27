use super::*;
use crate::{inventory::Stack, progression::MAX_ENHANCEMENT};

impl Dialogue {
    // Compact transcript of the screen data for headless service tests.
    pub(in crate::services) fn body(&self, p: &Profile) -> String {
        let mut text = format!(
            "{} · {} {} {} {} 金\n",
            self.site(),
            self.npc.at(p.city).2,
            self.npc.at(p.city).0,
            p.name,
            p.bag.gold
        );
        let mut append = |line: &Line| text += &format!("{} {}\n", line.label, line.value);
        match self.screen(p) {
            Screen::Options { rows, .. } => rows.iter().for_each(append),
            Screen::Details(offer) => {
                append(&offer.title);
                offer.quote.rows.iter().for_each(append);
                text += &offer.quote.note;
                if let Controls::Buy { quantity, quick } = offer.controls {
                    if quantity == 2 {
                        text += &format!("最大 {}", offer.quote.quantity);
                    }
                    if let Some(key) = quick {
                        text += key;
                    }
                }
            }
        }
        text
    }
}

#[test]
fn both_forge_previews_match_every_actual_upgrade_and_preserve_profile() {
    let mut p = Profile::default();
    p.bag.gold = 200_000;
    p.bag.grant(0, &[Stack::new(Item::Sand, 400)]).unwrap();
    p.progress.level = 40;
    p.progress.train(0).unwrap();
    for n in 0..MAX_ENHANCEMENT {
        p.progress.enhancement = n;
        let before = p.clone();
        for preview in [false, true] {
            let quote = forge(&p, preview);
            let mut actual = p.clone();
            let glow = actual.progress.glow();
            loop {
                actual.bag.enhance(&mut actual.progress).unwrap();
                if !preview || actual.progress.glow() > glow {
                    break;
                }
            }
            let lookup = |key: &str| &quote.rows.iter().find(|r| r.label == key).unwrap().value;
            assert!(lookup("攻击").contains(&format!(
                "→  {}",
                actual.school.stats(&actual.progress).attack
            )));
            assert!(lookup("淬锋砂").contains(&format!("剩余 {}", actual.bag.count(Item::Sand))));
            assert_eq!(lookup("预计余额"), &format!("{} 金", actual.bag.gold));
            let unlocked = actual.progress.glow() > glow;
            let label = if unlocked {
                "点亮剑光"
            } else {
                "下档剑光"
            };
            assert!(lookup(label).contains(&format!("+{}", (glow + 1) * 5)));
            assert_eq!(p, before);
        }
    }
}

#[test]
fn pack_quotes_show_both_shortfalls_and_reuse_existing_stacks() {
    let mut p = Profile::default();
    let mut shop = Dialogue::new(Npc::Trader);
    p.bag.slots = vec![Stack::new(Item::Buckle, Item::Buckle.limit()); CAPACITY - 1];
    p.bag.gold = 1;
    let product = Product::JourneyPack;
    let quote = shop.purchase(&p, product);
    assert!(quote.rows.iter().any(|line| line.value.contains("缺 1 格")));
    assert!(quote.rows.iter().any(|line| {
        line.value
            .contains(&format!("还差 {} 金", product.price() - 1))
    }));
    shop.quantity = 2;
    let quote = shop.purchase(&p, product);
    assert_eq!(quote.quantity, 0);
    assert!(quote.note.contains("可购 0 份"));
    p.bag.gold = 2 * product.price();
    p.bag.slots[0] = Stack::new(Item::SmallPill, Item::SmallPill.limit() - 5);
    let quote = shop.purchase(&p, product);
    assert_eq!(quote.quantity, 1);
    assert!(quote.note.contains("整单可购"));
    let mut bag = p.bag.clone();
    assert!(bag.buy(product, quote.quantity + 1, false).is_err());
    bag.buy(product, quote.quantity, false).unwrap();
    assert_eq!(bag.slots.len(), CAPACITY);
}

#[test]
fn handin_displays_the_next_technique_only_if_xp_reaches_it() {
    let mut p = Profile::default();
    p.progress.level = 29;
    let d = Dialogue::new(Npc::Ink);
    let action = Action::Claim(Quest::Pine);
    let ready = |terms: Quote| terms.rows.iter().any(|line| line.label == "武功进阶");
    p.progress.xp = p.progress.needed() - Quest::Pine.details().xp - 1;
    assert!(!ready(d.terms(action, &p)));
    p.progress.xp += 1;
    let before = p.clone();
    assert!(ready(d.terms(action, &p)));
    assert_eq!(p, before);
}
