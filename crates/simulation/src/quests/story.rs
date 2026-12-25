//! Chapter-one clues derive from the same claims as the gate and ferry.
//! No optional observation is an extra quest prerequisite or a reward.
use super::{Quest, Quests, Region, Stage};
use bevy::prelude::Vec2;

impl Quests {
    pub(crate) fn can_rescue(&self) -> bool {
        self.iron_down && !self.rescued()
    }

    /// Passenger service starts with the red rope. The cargo fleet waits
    /// for the bell to ring after the keeper receives the final report.
    pub(crate) fn caravan_open(&self) -> bool {
        self.claimed.contains(&Quest::Gorge)
    }

    pub(crate) fn gorge_route(&self, level: u16) -> &'static str {
        match level {
            0..=34 => "沉砚峡 · 先在峡口练剑，再寻妖王",
            35..=39 => "沉砚峡 · 出西隘，沿墨化石阵追踪妖王",
            40..=44 => "沉砚峡 · 查残碑，绕过重甲兵直抵关隘",
            45..=49 => "沉砚峡 · 过关隘，在封印台读碑备战",
            _ => "沉砚峡 · 穿过封印台，迎战沉砚妖王",
        }
    }

    pub(crate) fn briefing(&self, quest: Quest, level: u16) -> String {
        use Quest::*;
        if quest.city() == super::City::Tianque {
            return self.sky_briefing(quest, level);
        }
        if quest.city() == super::City::Beiming {
            return self.beiming_briefing(quest, level);
        }
        if quest.city() == super::City::Chixia {
            return self.chixia_briefing(quest, level);
        }
        match (self.stage(quest, level), quest) {
            (Stage::Active(_), Wolves) => "出南门，沿断辕坡的车辙寻找狼群。",
            (Stage::Active(_), Cargo) => "追踪茶田里的赤尾狐，拾取遗落的货签。",
            (Stage::Active(_), Pine) if level < 20 => {
                "出西门到松烟窑场，沿炉灰里的蹄印追到老松坡。"
            }
            (Stage::Active(_), Pine) => "查云松栈道的马铃碎片，沿山路清剿。全岭均可。",
            (Stage::Active(_), Reed) if level < 20 => "出东门查晒网埠的断绳。沿岸与芦荡均可清剿。",
            (Stage::Active(_), Reed) => "过听潮桥或回雁浅滩，沿绳结寻水寨。全渡均可。",
            (Stage::Done, Pine) if !self.ferry_open() => "墨坊已复工。另一路红绳，船工伍长篙认得。",
            (Stage::Done, Reed) if !self.pine_unlocked() => {
                "归帆埠已通客船。西岭马铃可交给制墨师查验。"
            }
            (Stage::Done, Pine | Reed) if !self.caravan_open() => {
                "两处绳结皆指望水楼，北闸已开。去找石伯问路。"
            }
            (Stage::Done, Gorge) => "晨钟重响，商队复航。可回封印台南侧再战妖王。",
            (Stage::Done, Pine | Reed) => "商队复航。墨坊复工，归帆埠的客船照旧往返。",
            _ => return self.status(quest, level),
        }
        .into()
    }

    pub(crate) fn reply(&self, quest: Quest) -> &'static str {
        match quest {
            Quest::Receipt => "旧签盖着十年前的印，账页却是上月才裁的。",
            Quest::LastLetter => "这封报平安的信，比叛逃名册还晚三日。",
            Quest::StarDial => "星盘逆拨一周，恰好回到旧历上的签发日。",
            Quest::LostNames => "用剑灰扑过纸面，守关将士的姓名又显出来了。",
            Quest::Ledgers => "同日两册，一封要守关，一封却命他们撤离。",
            Quest::RedSeal => "朱批掩住的是天衡失修的奏报。守军替人背了十年罪名。",
            Quest::Covenant => "盟书原文尚在。仪盘转定时避开剑路，外环散后立刻退出。",
            Quest::SkyGate => "守关人已复名。这次我亲手送信，让他们的家人听见天门重开的钟声。",
            Quest::EmptyBags => "林里的车辙，湖底的印模，哪头先查都成。",
            Quest::SnowTracks => "猎棚的灯亮了。车轴干净得很，驿车出关时是空的。",
            Quest::MirrorSeal => "铜羽朝向铸反了！顾砧认得这块印模的来路。",
            Quest::SwordLedger => "同一炉铜铸的令牌，三十面全送上了伏龙雪岭。",
            Quest::Beacons => "烽火又通了！看那面倒旗，校尉传的可是封关令？",
            Quest::FalseOrder => "我误信了假令。发令的机关藏在地宫，去找温衡。",
            Quest::BronzeBells => "听见第三响就看铜旗。退开旋轮，再贴近偃师。",
            Quest::NorthernFire => "北烽重燃，驿信终于到了。可这落款的长老已故去十年……",
            Quest::Wolves => "客栈又能开门迎客了。这些药，给你路上备着。",
            Quest::Caravan => "人平安就好。马铃和红绳，你先查哪头都成。",
            Quest::Cargo => "三张货签对得上，这批货确实从落铃驿发出。",
            Quest::Pine if self.ferry_open() => "马铃上的漆也是望水楼的。拿两份证词去开北闸吧。",
            Quest::Reed if self.pine_unlocked() => "绳上的烟灰与马铃相同！北闸有了放行的凭据。",
            Quest::Pine => "铃上有三道绳印。东边的船工或许认得这种绳结。",
            Quest::Reed => "红绳里夹着一撮松烟。拿给岑墨生看看。",
            Quest::Gorge => "你听，晨钟响了。归帆埠的商船终于能起锚了！",
            Quest::Letter => "青墨的船复航了，往赤霞送水的货车却翻在峡道里。快去覆车坡！",
            Quest::Cart => "货车夹板里藏着半卷水图。另一半，崖哨的掷矛手拿去裹矛了。",
            Quest::WaterMap => "两张纸正好合上。这两处绿洲都有白痕，去查查是什么盐。",
            Quest::Oasis => "果然是北渠里的盐！到日轮关去，闸机少了十二枚铜钉。",
            Quest::Sluice => "十二枚钉子都归了位。听，铜枢门后是谁在挥铲？",
            Quest::Sun => "抬闸！你看，第一股水已经过了量水台，往胡杨里去了。",
        }
    }

    pub(crate) fn town_note(&self, site: &str, default: &'static str) -> &'static str {
        match site {
            "赤霞驿" if self.water_restored() => "驿簿   ·   去往青墨镇的车上，添了两坛新井水。",
            "胡杨里" if self.water_restored() => {
                "井栏   ·   绞绳短了三尺。新洗的红枣晾满了墙头。"
            }
            "日轮关" if self.water_restored() => {
                "旧碑   ·   铜轮再转，活水入城。碑下的水槽已满。"
            }
            "量水台" if self.water_restored() => {
                "水尺   ·   今日的水线，恰好盖过最高的那道旧痕。"
            }
            "行商栈" if self.water_restored() => "货单   ·   删去十二只水囊，添上两匹新绸。",
            "听雨客栈" if self.caravan_open() => {
                "客簿   ·   头一行添了赤霞城商队，行李里塞满了黄沙。"
            }
            "听雨客栈" if self.rescued() => "客簿   ·   马夫报了平安，掌柜已把他的房钱勾销。",
            "望水楼" if self.caravan_open() => "钟楼   ·   水退三尺，石伯已把晨钟敲过三遍。",
            "砚心坪" if self.caravan_open() => {
                "石砚铭文   ·   水出北山，鱼首向南。铜鱼终于转回来了。"
            }
            "望水楼" if self.north_open() => "北闸   ·   闸门已开。过峡口，沿西隘寻墨化石阵。",
            "松烟墨坊" if self.pine_unlocked() => {
                "墨坊   ·   水碓又响了，岑墨生新刻了一批松烟山水印。"
            }
            "归帆埠" if self.caravan_open() => {
                "货单   ·   商船复航，头一批松烟已装船。往赤霞城的货尚待点收。"
            }
            "归帆埠" if self.ferry_open() => {
                "船牌   ·   客船通往白芦渡。货船还在等望水楼的钟声。"
            }
            _ => default,
        }
    }

    /// Map stops are the sole source of interaction positions. Reading a clue
    /// is repeatable and does not enter the dialogue pause during combat.
    pub(crate) fn discovery(
        &self,
        region: Region,
        local: Vec2,
    ) -> Option<(&'static str, &'static str)> {
        let &(name, place) = crate::terrain::stops(region)
            .iter()
            .find(|(_, p)| local.distance_squared(*p) < 3.4 * 3.4)?;
        let text = match (region, name) {
            (Region::Pine, "松烟窑场") if self.pine_unlocked() => {
                "炭窑复燃。新封的松烟箱上，落着墨坊的双鱼印。"
            }
            (Region::Pine, "松烟窑场") => "炉灰里压着马蹄印，绕过窑场，蹄印一路向老松坡去。",
            (Region::Pine, "老松坡") => "松枝挂着半截辔头。麻绳尾端，缠着一缕红丝。",
            (Region::Pine, "云松栈道") => {
                "桥板间卡着马铃碎片。铃舌沾了松烟，系带上有三道绳印。"
            }
            (Region::Reed, "晒网埠") if self.ferry_open() => {
                "晒网架下多了一排新桨，客船已能往返归帆埠。"
            }
            (Region::Reed, "晒网埠") => "一根红绳从渔网断口垂下。顺岸往东是浅滩，往西是桥。",
            (Region::Reed, "回雁浅滩") => "石缝里挂着浸水的红绳，绳结里竟裹着黑色松烟。",
            (Region::Reed, "水寨") => "寨门下搁着空箱，双鱼封印被刮去一半。船工认得这印。",
            (Region::Gorge, "墨化石阵") => {
                "墨迹沿石缝流向东边，越过石阵，路旁还能看见几块残碑。"
            }
            (Region::Gorge, "残碑") => "碑文残句   ·   钟声断，墨潮生。关隘之后，尚有封印。",
            (Region::Gorge, "封印台") if self.caravan_open() => {
                "旧印可唤妖王再战。站在阵心四至八米外，方能重启。"
            }
            (Region::Gorge, "封印台") => "决战之地无法施展归燕诀。留意地面预警，侧移避开直劈。",
            _ => super::chixia::scene_note(self, region, name)?,
        };
        let deck = crate::terrain::height(region, place);
        let visible = if deck > 0. {
            region.walkable(local) && (crate::terrain::height(region, local) - deck).abs() < 0.1
        } else {
            region.clear_line(local, place)
        };
        visible.then_some((name, text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        input::{Actions, Travel},
        movement::Hero,
        progression::Progress,
        scene::{Arenas, Scene},
        town::Visit,
    };

    #[test]
    fn observations_use_the_live_landmarks_without_affecting_rewards_or_travel() {
        let mut arenas = Arenas::default();
        let mut q = Quests::default();
        q.refresh(15);
        let original = q.clone();
        for region in [Region::Pine, Region::Reed, Region::Gorge] {
            let mut seen = 0;
            for &(name, point) in crate::terrain::stops(region) {
                let Some((label, text)) = q.discovery(region, point) else {
                    continue;
                };
                assert_eq!(name, label);
                seen += 1;
                let mut hero = Hero::field(region, point);
                let scene = Scene::Field(region);
                let mut visit = Visit {
                    scene,
                    ..Default::default()
                };
                let read = Actions {
                    travel: Some(Travel::Interact),
                    ..Default::default()
                };
                for _ in 0..2 {
                    visit.travel(&read, &q, &Progress::default(), &mut hero, &mut arenas);
                    assert_eq!(hero.recall.notice.take(), Some(text));
                    assert!(!visit.reading && !visit.map);
                    assert_eq!(visit.scene, scene);
                }
                hero.launch(8.);
                visit.travel(&read, &q, &Progress::default(), &mut hero, &mut arenas);
                assert!(hero.recall.notice.is_none());
            }
            assert_eq!(seen, 3, "{region:?}");
            assert!(q.discovery(region, region.entry()).is_none());
        }
        assert_eq!(q, original);
    }
}
