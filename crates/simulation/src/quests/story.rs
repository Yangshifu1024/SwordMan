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
            0..=34 => "沉砚峡 · 先在峡口练招，再寻沉砚钟主",
            35..=39 => "沉砚峡 · 出西隘，沿沉砚石阵追踪沉砚钟主",
            40..=44 => "沉砚峡 · 查残碑，绕过重甲兵直抵关隘",
            45..=49 => "沉砚峡 · 过关隘，在镇水堰台读碑备战",
            _ => "沉砚峡 · 穿过镇水堰台，迎战沉砚钟主",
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
            (Stage::Active(_), MorningBell) => "去砚心坪看逆转的铜鱼，再往东南归帆埠查那条空船。",
            (Stage::Active(_), Cargo) => "追踪茶田里的赤尾狐，拾取遗落的货签。",
            (Stage::Active(_), Outpost) => "到歇马棚查看木柱上的鸣镝箭痕，并击退设卡的山匪。",
            (Stage::Active(_), HerbAid) => "去云脚茶田采药坡查看药篓线索，击败盘踞的狼王。",
            (Stage::Active(_), FirstForge) => "带上淬锋砂去西街鸣铁铺，请鲁九锤将兵器淬炼至 +5。",
            (Stage::Active(_), FordLedger) => "过芦花浅滩查验翻覆货车底下的账册，击败山匪头目。",
            (Stage::Active(_), Pine) if level < 20 => {
                "出西门到松烟窑场，沿炉灰里的蹄印追到老松坡。"
            }
            (Stage::Active(_), Pine) => "查云松栈道的马铃碎片，沿山路清剿。全岭均可。",
            (Stage::Active(_), ChainWolf) => "往茶马古道松林深处寻找颈挂断链的啸月苍狼。",
            (Stage::Active(_), Reed) if level < 20 => "出东门查晒网埠的断绳。沿岸与芦荡均可清剿。",
            (Stage::Active(_), Reed) => "过听潮桥或回雁浅滩，沿绳结寻水寨。全渡均可。",
            (Stage::Active(_), MistTrial) => "去西北角青岚庭南门按 E 挑战，击败四名演武守卫。",
            (Stage::Active(_), HomeBoat) => {
                "先在槐荫里踩矮墙跃上挂渔网那户屋顶取船契，再去白芦渡苇洲寻竹篙。"
            }
            (Stage::Active(_), PlankBell) => "沿云松栈道寻找桥缝碎铃，并击退炭窑刀客与山豕。",
            (Stage::Active(_), OldKiln) => "先后踏勘老松坡与伐木场古窑，驱逐拱塌烟道的獠牙山豕。",
            (Stage::Active(_), FakeSeal) => "直取松烟岭山寨，查验私刻双鱼伪印并击败负炭寨主。",
            (Stage::Active(_), SunkenBell) => "渡过河道进白芦渡水寨，查验空箱并击败螯甲水将。",
            (Stage::Active(_), KilnBoar) => "深入松烟岭落松坳，除掉撞塌炭窑的裂窑山猪王。",
            (Stage::Active(_), Breakthrough) => {
                "三十级三招初成，再败任意野外头目、首领或青岚庭四卫印证身手。"
            }
            (Stage::Active(_), StoneStele) => "勘验沉砚石阵水痕与古治水残碑，击败镇碑卫。",
            (Stage::Active(_), RiverCroc) => "去白芦渡南汊水岸，讨伐撞毁漕船的覆舟巨鼍。",
            (Stage::Active(_), FourGates) => {
                "依次踏勘茶马响石桥、松烟分岭亭、白芦听潮桥与沉砚断崖。"
            }
            (Stage::Active(_), BrokenStele) => "赴沉砚峡残碑侧谷，讨伐负碑行凶的断碑狂徒。",
            (Stage::Done, Pine) if !self.ferry_open() => "墨坊已复工。另一路红绳，船工伍长篙认得。",
            (Stage::Done, Reed) if !self.pine_unlocked() => {
                "归帆埠已通客船。西岭马铃可交给制墨师查验。"
            }
            (Stage::Done, Pine | Reed) if !self.caravan_open() => {
                "两处绳结皆指望水楼，北闸已开。去找石伯问路。"
            }
            (Stage::Done, Gorge) => "晨钟重响，商队复航。可回镇水堰台南侧再战沉砚钟主。",
            (Stage::Done, Pine | Reed) => "商队复航。墨坊复工，归帆埠的客船照旧往返。",
            (Stage::Done, q) => return self.reply(q).into(),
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
            Quest::MorningBell => "鱼头指北、空船送槌，北闸那头怕是有人动了手脚。",
            Quest::Caravan => "人平安就好。马铃和红绳，你先查哪头都成。",
            Quest::Cargo => "三张货签对得上，这批货确实从落铃驿发出。",
            Quest::Outpost => "鸣镝箭上染着黑石粉，北峡与南道竟是一伙人动的手。",
            Quest::HerbAid => "多亏你保下药篓，茶道上受伤的脚夫总算有药可敷。",
            Quest::FirstForge => "刃口起了一线白芒，往后打硬仗趁手多了。这两份砂留着再淬。",
            Quest::FordLedger => "撕走的那页对得上码头暗账，这批货果然想走水路偷运。",
            Quest::Pine if self.ferry_open() => "马铃上的漆也是望水楼的。拿两份证词去开北闸吧。",
            Quest::Reed if self.pine_unlocked() => "绳上的烟灰与马铃相同！北闸有了放行的凭据。",
            Quest::Pine => "铃上有三道绳印。东边的船工或许认得这种绳结。",
            Quest::Reed => "红绳里夹着一撮松烟。拿给岑墨生看看。",
            Quest::PlankBell => "这截铜铃漆着望水楼的桐油红，劫钟槌的贼人准定走过西岭。",
            Quest::FakeSeal => "尾鳍刻反了半寸，好拙劣的假印！西岭窑口这下能安心复工了。",
            Quest::SunkenBell => "好个盗槌禁航的毒计，待水退了咱们照旧走船！",
            Quest::StoneStele => "古碑写得明白，钟主拦堰蓄水才害得全镇井水倒灌。",
            Quest::HomeBoat => "阿芦是个好孩子！我把灯重新挂起来，等他风平浪静归家。",
            Quest::OldKiln => "背阴老松慢火取的顶烟最匀，修补镇碑石刻正用得上。",
            Quest::FourGates => "四处咽喉地理尽入图卷，日后行商出镇心里就有数了。",
            Quest::MistTrial => "架势稳当，收放有度！青岚庭随时留着你练招的位置。",
            Quest::Breakthrough => "招意贯通，刚柔相济。江湖路远，往后全靠这一身真功夫。",
            Quest::ChainWolf => "那截断链刻着北关军驿的炉号，日后若去北溟关或许用得上。",
            Quest::KilnBoar => "老猪王一除，西岭窑工夜里总算敢守着火炉烧烟了。",
            Quest::RiverCroc => "挣断渔网的巨鼍伏法，南汊漕船总算能安心夜航了。",
            Quest::BrokenStele => "残碑重立，山道清净。前面便是镇水堰台，多加小心！",
            Quest::Gorge => "你听，晨钟响了。堰水退落，归帆埠的商船终于能起锚了！",
            Quest::Letter => "青墨的船复航了，往赤霞送水的货车却翻在峡道里。快去覆车坡！",
            Quest::DryCanal => "量水台刻度与桥下残泥对得上，上游暗闸确实被人动了手脚。",
            Quest::PoplarRope => "晒干的浸油麻绳结实得很，枣婆婆打水总算不必悬着心了。",
            Quest::NightMarket => "铁钉草鞋印一路通向西门峡道，晒沙桥夜里总算消停下来。",
            Quest::RedForge => "炉火淬过的刃口锋芒骤亮，这四份淬锋砂留着往后再开锋。",
            Quest::Cart => "货车夹板里藏着半卷水图。另一半，崖哨的掷矛手拿去裹矛了。",
            Quest::WaterMap => "两张纸正好合上。这两处绿洲都有白痕，去查查是什么盐。",
            Quest::SandTrial => "步法沉稳，沙地里也站得住脚。飞沙武馆随时留着你练剑的场子。",
            Quest::CanyonLedger => "账单记明十二袋淡水运往东路流沙营，去那头查个水落石出。",
            Quest::RedRaiders => "峡道赤甲退散，过往驼队总算能顺顺当当走过西门外了。",
            Quest::Oasis => "果然是北渠里的盐！到日轮关去，闸机少了十二枚铜钉。",
            Quest::OasisSeeds => "泉眼周围护住了，这批沙枣幼苗总算能熬过旱季。",
            Quest::CanyonBlade => "断崖狂刀伏法，枯河滩一带的商路清静多了。",
            Quest::CamelBells => "这串驼铃刻着旧货栈编号，总算能给失散的伙计一个交代。",
            Quest::DuneSluice => "暗渠直通北关日轮遗址，截水主谋就在里头。",
            Quest::WindShelter => "木桩补齐、沙羚驱散，驼队在避风湾又能安心歇脚了。",
            Quest::Sluice => "十二枚钉子都归了位。听，铜枢门后是谁在挥铲？",
            Quest::DuneScorpion => "黄沙毒蝎王除掉后，药市进出流沙古道踏实多了。",
            Quest::StoneDial => "石盘刻槽清通，左右两渠终于能按刻度匀水分流。",
            Quest::WaterAtlas => "四处水道咽喉尽数入志，往后修渠护水都有据可查。",
            Quest::SandMastery => "刀锋稳健，进退有度。赤霞武试这一关你已然闯过。",
            Quest::GateKey => "镇闸铜钥归位，铜枢门后的铁栓已可推开了。",
            Quest::Sun => "抬闸！你看，第一股水已经过了量水台，往胡杨里去了。",
            Quest::BronzeLion => "赤曜铜狮偃旗，列柱场侧殿再无伏火之虞。",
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
            "槐荫里" if self.home_boat_done() => {
                "井栏   ·   船家阿芦托人捎回了信，小院檐下又点亮了灯。"
            }
            "望水楼" if self.caravan_open() => "钟楼   ·   水退三尺，石伯已把晨钟敲过三遍。",
            "砚心坪" if self.caravan_open() => {
                "石砚铭文   ·   水出北山，鱼首向南。铜鱼终于转回来了。"
            }
            "望水楼" if self.north_open() => "北闸   ·   闸门已开。过峡口，沿西隘寻沉砚石阵。",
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
            (Region::Reed, "水寨") => "寨门下搁着空箱，双鱼封条被刮去一半。船工认得这印。",
            (Region::Gorge, "沉砚石阵") => {
                "石阵缝里淤着黑砚石粉，越过石阵，路旁还能看见几块残碑。"
            }
            (Region::Gorge, "残碑") => "碑文残句   ·   钟声断，黑水涨。关隘之后，旧堰拦江。",
            (Region::Gorge, "镇水堰台") if self.caravan_open() => {
                "堰台可再战沉砚钟主。站在阵心四至八米外，方能重新迎战。"
            }
            (Region::Gorge, "镇水堰台") => "决战之地无法施展归燕诀。留意地面预警，侧移避开直劈。",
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
mod tests;
