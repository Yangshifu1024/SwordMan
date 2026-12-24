//! Scene-specific speech is read-only. The same quest record drives the
//! greeting, topic, confirmation and the physical state of the town.
use super::{Dialogue, Npc, Profile, Quest};
use crate::quests::Stage;

impl Dialogue {
    pub(crate) fn greeting(&self, p: &Profile) -> &'static str {
        if p.city == crate::scene::City::Tianque {
            return p.quests.sky_greeting(self.npc);
        }
        if p.city == crate::scene::City::Beiming {
            return p.quests.beiming_greeting(self.npc);
        }
        if p.city == crate::scene::City::Chixia {
            return p.quests.chixia_greeting(self.npc);
        }
        if self.npc == Npc::Clerk && p.progress.level >= 50 {
            return "驿车已备好，持这封信去赤霞城问水。";
        }
        use Npc::*;
        let q = &p.quests;
        match self.npc {
            Keeper if q.caravan_open() => "晨钟敲了三遍，货船已经离埠了。",
            Keeper if q.ready(Keeper).is_some() => "一夜之间水退三尺。峡里可有消息？",
            Keeper if q.north_open() => "两桩事都查清了，过了北闸可要当心。",
            Keeper => "且慢！今早水尺又涨了三寸。",
            Inn if q.caravan_open() => "打西边来了新客，门外的车马都停满了。",
            Inn if q.rescued() => "马夫平安就好。热茶还在，坐下慢慢说。",
            Inn => "炉上的茶还热着，少侠先歇歇脚？",
            Clerk if q.caravan_open() => "铜鱼又朝南了，今早的货单足足有三尺。",
            Clerk => "旧道岔口多，容我替你在图上画一笔。",
            Coach if q.north_open() => "进峡之前，要不要再练一次闪身？",
            Coach => "手上要稳，脚下要活。来，咱们过两招。",
            Smith if q.caravan_open() => "商船都在赶工，今日得多打一炉锚钉。",
            Smith => "火候正好，且把你的剑拿来瞧瞧。",
            Granny if q.caravan_open() => "井水落回第三块石头了。你听听这钟声！",
            Granny => "又来瞧井水？来，先尝块新蒸的糕。",
            Ink if q.pine_unlocked() => "松烟到了，第一方山水印就留给你。",
            Ink => "一钱松烟，半盏清水。少侠可要留个印？",
            Herbalist if q.north_open() => "进峡的路难走，先看看药囊还剩几丸。",
            Herbalist => "药篓里还有几味新采的草药，少侠看看？",
            Trader if q.caravan_open() => "商队复航，这两箱新货才刚卸下来！",
            Trader => "药包、杂货都在这儿，买卖随你挑。",
            Boatman if q.caravan_open() => "满舱的松烟要发走了。客船照常开。",
            Boatman if q.ferry_open() => "顺着水势走，这一程快得很。",
            Boatman => "河上雾重，昨夜竟漂来一条空船。",
            Driver if q.caravan_open() => "又听见马铃了！这趟货得往西边送。",
            Driver if q.rescued() => "多谢少侠相救！马还认得回城的路。",
            Driver if q.can_rescue() => "铁辕倒了？劳烦少侠替我解开这绳子！",
            Driver => "轻声些，劫车的贼人还在近处。",
        }
    }

    pub(super) fn subject(&self, p: &Profile) -> &'static str {
        if p.city == crate::scene::City::Tianque {
            return "打听宗门旧案";
        }
        if p.city == crate::scene::City::Beiming {
            return p.quests.beiming_subject(self.npc);
        }
        if p.city == crate::scene::City::Chixia {
            return p.quests.chixia_subject(self.npc);
        }
        use Npc::*;
        let q = &p.quests;
        match self.npc {
            Keeper if q.caravan_open() => "听石伯说复航后的晨钟",
            Keeper if q.north_open() => "打听封印台与妖王",
            Keeper => "核对钟槌与北闸线索",
            Inn | Trader | Boatman | Driver if q.caravan_open() => "询问复航后的商队",
            Inn => "打听南路商队与晨钟",
            Clerk => "问问砚池铜鱼",
            Coach => "询问演武规矩",
            Smith => "辨认钟槌上的錾纹",
            Granny => "打听船家、井水与上屋顶的近路",
            Ink if q.pine_unlocked() => "问问墨坊复工的事",
            Ink => "核对商队货箱封印",
            Herbalist => "请教用药",
            Trader => "打听白芦渡的消息",
            Boatman => "调查空船与红绳",
            Driver => "询问商队的下落",
        }
    }

    pub(super) fn talk(&self, p: &Profile) -> String {
        if p.city == crate::scene::City::Tianque {
            return p.quests.sky_talk(self.npc, p.progress.level);
        }
        if p.city == crate::scene::City::Beiming {
            return p.quests.beiming_talk(self.npc, p.progress.level);
        }
        if p.city == crate::scene::City::Chixia {
            return p.quests.chixia_talk(self.npc, p.progress.level);
        }
        use Npc::*;
        let q = &p.quests;
        match self.npc {
            Inn if q.caravan_open() => "你瞧，客簿上头一行是赤霞城的商队。\n赶车的说那边天旱，特地灌满了水囊。",
            Inn if q.rescued() => "我已替马夫记下平安信。\n铃上的松烟西岭有，红绳倒像是白芦渡的。",
            Inn => "没听见钟，我还当是天亮早了。\n昨儿南路来的车队没进城，车辙还在南门外。\n若在落铃驿见着马夫，替我捎个平安信。",
            Clerk if q.caravan_open() => "水位一退，铜鱼的头便转回了南边。\n我给头船开了张货单，上头写着松烟二十斤。",
            Clerk if q.north_open() => "铜鱼朝着北闸，这逆流的源头怕是在峡里。\n出峡口取西隘，顺着墨迹便能摸到石阵。",
            Clerk => "昨日鱼头朝南，今早却指着北闸。\n从这儿过双鱼桥，顺着河岸往南走，\n归帆埠还有条逆水而来的空船。",
            Keeper => match q.stage(Quest::Gorge, p.progress.level) {
                Stage::Done => "晨钟一起，旧水道就通了，货船正往下游去。\n想再会妖王，站在阵心四至八米外重启旧印。",
                Stage::Deliver => "钟槌已经架好。待你把峡里的事禀明，\n我便敲响晨钟，让商队起锚！",
                Stage::Active(_) => return format!("{}。\n妖王举刃时避开直劈，见墨潮先寻空隙。\n踏进阵心便用不了归燕诀，先把药备齐。", q.gorge_route(p.progress.level)),
                Stage::Training => return format!("北闸已开。想追查晨钟，先练到三十级。\n{}", q.status(Quest::Gorge, p.progress.level)),
                Stage::Locked if !q.rescued() => "空船上的钟槌正是望水楼丢的。\n去南路落铃驿找马夫，他见过劫车的人。",
                Stage::Locked if q.pine_unlocked() => "松烟马铃已经查清，北闸还差一份凭据。\n去归帆埠，找伍长篙问空船红绳。",
                Stage::Locked if q.ferry_open() => "船工认下红绳，北闸还差一份凭据。\n去松烟墨坊，请岑墨生辨一辨马铃。",
                Stage::Locked => "北闸还缺两份凭据，先查哪边都成。\n松烟马铃交墨坊，空船红绳交归帆埠。",
            },
            Coach if q.north_open() => "庭门仍可练招，也可挑战守卫。\n重甲兵起手慢，别硬拼，先闪过正面再出剑。",
            Coach => "庭门在旁边，可独自练招，也可挑战守卫。\n重剑虽沉，挑起对手后仍能跃起追斩。",
            Smith => "铜箍上两尾鱼，尾鳍还刻着细浪。\n这是我给望水楼打的，去找石伯核对吧。",
            Granny if q.caravan_open() => "水退下去，井口又露出了第三块石头。\n从井西头船家门前的小巷踩矮墙，能上屋顶。",
            Granny => "井水一夜漫过了旧水印，怪得很。\n井西头挂渔网那户，正是失踪船家的住处。\n沿小巷踩上矮墙，再借一步就能上屋顶。",
            Ink if q.pine_unlocked() => "马铃上的松烟与新货一模一样。\n水碓又转起来了，新刻的山水印在这边。",
            Ink if p.progress.level >= 20 => "灰里那截铃舌，怕是运料时掉的。\n从云松栈道过岭查查，留意山寨里的伏兵。",
            Ink => "这枚墨印是南路商队的，货箱沾了松烟。\n出西门去松烟窑场，沿蹄印寻老松坡。\n等供料恢复，我就能刻松烟山水印了。",
            Herbalist => return format!("药力过盛，溢出的气血留不住。\n米糕、金疮药和还丹共用三息间隔。\n挑好药后按 {}，就能设作随身常用。", self.medicine_label),
            Trader if q.caravan_open() => "新装的货箱都盖着双鱼印。\n赤霞城传来口信，下一趟得多带几车清水。",
            Trader if q.ferry_open() => "白芦渡客船已开，货船还在等晨钟。\n你若走陆路，东门照常通行。",
            Trader => "去白芦渡走东门最稳妥。\n等水路通了，归帆埠有船往返。",
            Boatman if q.caravan_open() => "这回把三道红绳系在了头船桅上。\n货船走大河，客船仍在白芦渡和归帆埠往返。",
            Boatman if q.ferry_open() => "三道绳结已查清，我先把客船撑起来。\n不等望水楼的晨钟，货船还不能走。",
            Boatman if p.progress.level >= 20 => "回雁浅滩的石缝里也有三道绳结。\n若要进水寨，当心墙后的弩手。",
            Boatman => "这条船昨夜给南路商队运过货。\n船舱里只剩一根湿透的钟槌，缠着三道红绳。\n沿晒网埠的网架找，兴许还能找到断口。",
            Driver if q.caravan_open() => "商船已经起锚，马队也该动身了。\n赶路前，我还得去听雨客栈灌两壶水。",
            Driver if q.can_rescue() => "他们走远了。替我松开绳子，咱们再细说。",
            Driver if !q.rescued() => "铁辕堵着路，先制服他，咱们再说。",
            Driver => "他们把红绳往钟槌上缠了三道，说要送去白芦渡。\n你瞧，马铃上还沾了西岭的松烟。\n东渡、西岭，两条路你先走哪边都成。",
        }.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        inventory::{CAPACITY, Item, Stack},
        scene::Region,
        services::{Action, Effect},
        wild::Kind,
    };
    use bevy::prelude::{ButtonInput, KeyCode};

    fn submit(d: &mut Dialogue, p: &mut Profile) -> Result<Effect, String> {
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::Enter);
        d.input(&keys, p)
    }

    #[test]
    fn a_second_claim_can_be_chosen_without_forcing_the_first() {
        let mut p = Profile::default();
        p.progress.level = 15;
        p.quests.refresh(15);
        for _ in 0..Quest::Wolves.details().target {
            p.quests.kill(Region::Chama, Kind::Wolf);
        }
        p.quests.kill(Region::Chama, Kind::Iron);
        assert!(p.quests.can_rescue());
        p.quests.rescue().unwrap();
        assert!(!p.quests.can_rescue());
        p.quests.refresh(15);
        let mut inn = Dialogue::new(Npc::Inn);
        let menu = inn.menu(&p);
        assert_eq!(menu.len(), 6);
        assert_eq!(menu[0], Action::Claim(Quest::Wolves));
        assert_eq!(menu[1], Action::Claim(Quest::Caravan));
        inn.select(1);
        assert_eq!(submit(&mut inn, &mut p), Ok(Effect::None));
        assert!(matches!(submit(&mut inn, &mut p), Ok(Effect::Save(_))));
        assert_eq!(p.quests.ready(Npc::Inn), Some(Quest::Wolves));
        assert_eq!(p.bag.gold, Quest::Caravan.details().gold);
        for _ in 0..Quest::Reed.details().target {
            p.quests.kill(Region::Reed, Kind::Hook);
        }
        p.quests.collect(Item::Quest, 3);
        p.bag.grant(0, &[Stack::new(Item::Quest, 3)]).unwrap();
        let mut boat = Dialogue::new(Npc::Boatman);
        assert_eq!(
            &boat.menu(&p)[..2],
            &[Action::Claim(Quest::Cargo), Action::Claim(Quest::Reed)]
        );
        assert_eq!(Dialogue::return_ferry().menu(&p), vec![Action::Ferry]);
        boat.select(1);
        assert_eq!(submit(&mut boat, &mut p), Ok(Effect::None));
        assert!(matches!(submit(&mut boat, &mut p), Ok(Effect::Save(_))));
        assert!(p.quests.ferry_open() && !p.quests.caravan_open());
        assert_eq!(p.quests.ready(Npc::Boatman), Some(Quest::Cargo));
        assert_eq!(p.bag.count(Item::Quest), 3);
    }

    #[test]
    fn cargo_sails_only_after_a_successful_final_claim_in_either_order() {
        for west_first in [true, false] {
            let mut p = Profile::default();
            p.progress.level = 30;
            p.quests.kill(Region::Chama, Kind::Iron);
            p.quests.rescue().unwrap();
            p.quests.refresh(30);
            let keeper = Dialogue::new(Npc::Keeper);
            let mut branches = [
                (Quest::Pine, Region::Pine, Kind::Tusk),
                (Quest::Reed, Region::Reed, Kind::Hook),
            ];
            if !west_first {
                branches.reverse();
            }
            for (i, (quest, region, kind)) in branches.into_iter().enumerate() {
                for _ in 0..quest.details().target {
                    p.quests.kill(region, kind);
                }
                p.quests
                    .deliver(quest, quest.details().npc, &mut p.progress, &mut p.bag)
                    .unwrap();
                if i == 0 {
                    assert!(
                        keeper
                            .talk(&p)
                            .contains(if west_first { "红绳" } else { "马铃" })
                    );
                }
                assert_eq!(p.quests.north_open(), i == 1);
                assert!(!p.quests.caravan_open());
            }
            for (level, place) in [
                (30, "峡口"),
                (35, "西隘"),
                (40, "残碑"),
                (45, "封印台"),
                (50, "妖王"),
            ] {
                assert!(p.quests.briefing(Quest::Gorge, level).contains(place));
            }
            p.quests.kill(Region::Gorge, Kind::Boss);
            assert!(!p.quests.caravan_open());
            p.bag.slots.resize(CAPACITY, Stack::new(Item::RareGear, 1));
            let mut d = keeper.clone();
            assert_eq!(submit(&mut d, &mut p), Ok(Effect::None));
            let before = p.clone();
            assert!(submit(&mut d, &mut p).is_err());
            assert_eq!(p, before);
            p.bag.slots.pop();
            assert!(matches!(submit(&mut d, &mut p), Ok(Effect::Save(_))));
            let q = serde_json::from_str::<crate::quests::Quests>(
                &serde_json::to_string(&p.quests).unwrap(),
            )
            .unwrap();
            q.validate().unwrap();
            assert!(q.caravan_open() && q.ferry_open());
            assert!(keeper.greeting(&p).contains("货船"));
            assert!(Dialogue::new(Npc::Trader).talk(&p).contains("赤霞城"));
            assert!(q.town_note("归帆埠", "").contains("商船复航"));
            assert_eq!(q.ready(Npc::Keeper), None);
        }
    }
}
