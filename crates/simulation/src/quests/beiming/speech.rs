//! Optional dialogue has no side effects. The visible state of the beacon
//! changes on delivery, never on sighting an enemy or reading a clue.
use super::{Beiming, Npc, Npc::*, Quest::*, Quests};

impl Quests {
    pub(crate) fn beiming_greeting(&self, npc: Npc) -> &'static str {
        match npc {
            Clerk if self.claimed.contains(&NorthernFire) => {
                "北行头一封回信，竟是十年前故人的笔迹。"
            }
            Clerk if self.claimed.contains(&FalseOrder) => "秦关尉不肯再接内殿的令了。",
            Clerk if self.claimed.contains(&EmptyBags) => "一片铜羽，一路空车。你查到哪儿了？",
            Clerk if self.water_restored() => "沈驿托你来的？北边回了三封空袋。",
            Clerk => "过路的侠士，帮我看一眼这几封空袋吧。",
            Granny if self.claimed.contains(&SnowTracks) => "猎棚的灯我重新点上了，夜里也能认路。",
            Granny => "辙深半指，连个人都没载。",
            Boatman if self.claimed.contains(&MirrorSeal) => "印是反的，湖里那道影子才是正的。",
            Boatman => "冰眼没封，底下有东西晃人眼。",
            Trader if self.claimed.contains(&Beacons) => "烽火是亮了，旗语倒着读才通。",
            Trader => "三声角响，一烽也没应。缺什么军需？",
            Keeper if self.claimed.contains(&NorthernFire) => "关外传来平安信。多谢少侠！",
            Keeper if self.claimed.contains(&FalseOrder) => "是我错信了封关令，险些误了关外将士。",
            Keeper => "军驿停递。民用驿车还走，放心。",
            Ink if self.claimed.contains(&BronzeBells) => "第三组铜铃一响，便留意那面旗。",
            Ink => "铜羽齿短了一分，落印便会倒转。",
            Smith if self.claimed.contains(&SwordLedger) => "同一炉铜，怎么偏有一面刻反了？",
            Smith => "剑上的霜抹去，我来看看刃口。",
            Herbalist => "炉火正旺，还魂丹和玉露丸都备齐了。",
            Inn => "肩上的雪先掸一掸，灶边留着热汤。",
            Coach => "上校场来，先试一回迎风收剑。",
            Driver => "卸了信袋，车照常发。",
        }
    }

    pub(crate) fn beiming_subject(&self, npc: Npc) -> &'static str {
        match npc {
            Clerk if self.claimed.contains(&NorthernFire) => "查问天阙回执",
            Clerk => "看看北行驿袋",
            Granny => "请教辨认雪下车辙",
            Boatman => "打听冰眼里的铜印",
            Smith => "核对旧磅房炉号",
            Keeper => "查验封关文书",
            Trader => "请教烽火传讯",
            Ink => "问铜羽机关",
            Coach => "请教躲避连冲的步法",
            Herbalist => "比比玉露丸和九转还魂丹",
            Inn => "询问松灯客栈的灯号",
            Driver => "打听关外路况",
        }
    }

    pub(crate) fn beiming_talk(&self, npc: Npc, level: u16) -> String {
        if let Some(q) = self.ready_at(Beiming, npc) {
            return format!("「{}」查清了？\n把见闻讲给我，酬谢已经备下。", q.name());
        }
        match npc {
            Clerk if self.claimed.contains(&NorthernFire) => {
                let next = if level < 150 {
                    "练至 Lv.150 可乘驿车赴天阙城查明此事。"
                } else {
                    "去天阙城的驿车已备好，到迎云驿找苏澄。"
                };
                return format!(
                    "天阙一位长老签了回执。\n我十年前给他送过最后一封家书，\n那封信是我亲手放进他棺里的。\n{next}"
                );
            }
            Clerk if self.claimed.contains(&BronzeBells) => "入内殿留意铜旗。先避直线，再穿双铃。\n若曾提前打过偃师，接下委托后须再战。",
            Clerk if self.claimed.contains(&EmptyBags) => "何朔见过雪里的车辙，陶九识得湖里的印。\n先找谁都成，两份证据都齐了再去铁作房。",
            Clerk => "北行信袋一连三回空着回来，封蜡却好好的。\n去我左手边的木案，每封都拆开看看。\n南来北往的客车仍照常发。",
            Granny => "西门外有一段雪辙坡。\n重车压雪深，轴眼里能揉进半把砂。\n看看那根车轴，再向伐木匪讨个说法。",
            Boatman => "过冰埠沿岸走，到冰眼浅滩往水下看。\n鱼网打过来时先靠岸，莫站在扇口。",
            Smith => "矿车过秤，炉号在旧磅房的账本上。\n炉盔监工甩链时绕到侧后。",
            Trader => "沿雪岭从一烽走到三烽，逐处检查遮火板。\n看清旗上的燕尾，倒挂时旗语恰好相反。",
            Keeper if self.claimed.contains(&FalseOrder) => "守军停递家书，全因一张伪令。\n要追发令的人，先去文案房问温衡。",
            Keeper => "断旗校尉带走了原令。先击败他，\n再在他驻守的旗杆旁查验那张令纸。",
            Ink => "地宫外环通往铜羽廊，三组铃依次敲过。\n听不清也无妨，单羽、双羽、逆羽，\n看清铃上的纹样便知真伪。",
            Coach => "校尉每举一次旗，便重新选一次方向。\n躲过头一冲，等他再举旗才走第二步。",
            Herbalist if level < 120 => "九转还魂丹现在就能买，补六成气血。\n若你气血尚浅，玉露丸也许更合算。",
            Herbalist => "九转还魂丹补六成气血，玉露丸补两千五。\n选哪一种随身带，由你自己定。",
            Inn => "檐下松灯长明。想让归燕诀认这盏灯，\n记得亲自来我这里登记。",
            Driver => "风雪再大也不停客车。\n只是北行军书，一封都没过关。",
        }.into()
    }
}
