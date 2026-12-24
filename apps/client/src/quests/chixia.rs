//! The caravan's water ledger. Progress comes from the credited kills and
//! hand-ins above. Optional observations and dialogue never mutate the file.
use super::{Npc, Quest, Quests, Region, Stage};
use crate::scene::City::Chixia;

#[cfg(test)]
mod tests;

impl Quests {
    pub(crate) fn water_restored(&self) -> bool {
        self.claimed.contains(&Quest::Sun)
    }

    pub(super) fn chixia_status(&self, q: Quest, level: u16) -> String {
        let d = q.details();
        if let Some(prior) = self.missing(q) {
            return format!("先交付「{}」", prior.name());
        }
        if level < d.level {
            let area = match level {
                0..=49 => "青墨镇周边",
                50..=55 => "赤岩峡道 · 覆车坡",
                56..=59 => "赤岩峡道 · 西崖哨",
                60..=64 => "赤岩峡道 · 砂壁隘",
                65..=69 => "流沙古道 · 沙图驿",
                70..=77 => "流沙古道 · 东西绿洲",
                78..=79 => "流沙古道 · 避风湾",
                80..=84 => "日轮遗址 · 残渠",
                85..=89 => "日轮遗址 · 日轮坛",
                _ => "日轮遗址 · 引水塔",
            };
            return format!(
                "Lv.{level} / {}   还差 {} 级   {area}",
                d.level,
                d.level - level
            );
        }
        if self.complete(q) {
            let (name, site, _) = d.npc.at(Chixia);
            return format!("回赤霞城 · {site}找{name}");
        }
        if q == Quest::Sun {
            return "日轮遗址 · 过铜枢门迎战日轮闸主".into();
        }
        format!(
            "{}   {} / {}",
            d.task,
            self.active.get(&q).copied().unwrap_or(0),
            d.target
        )
    }

    pub(super) fn chixia_briefing(&self, q: Quest, level: u16) -> String {
        use Quest::*;
        match (q, self.stage(q, level)) {
            (Letter, Stage::Active(_)) => "去赤霞驿找驿丞，核实青墨镇来的货单。",
            (Cart, Stage::Active(_)) => "从西门到覆车坡，沿峡道查失货。双刃客腰间系着红布。",
            (WaterMap, Stage::Active(_)) => "西崖哨和东崖哨都有掷矛手。沿台面两头的缓坡上去。",
            (Oasis, Stage::Active(_)) => "从东门沿沙图驿前行。查两座绿洲的盐痕，提防吹箭。",
            (Sluice, Stage::Active(_)) => "出北关，沿残渠往日轮坛走。铜枢卫胸前藏着闸钉。",
            (Sun, Stage::Active(_)) if level < 100 => {
                "过引水塔和闸机，北行至铜枢门。闸主百级，备好玉露丸。"
            }
            (Sun, Stage::Active(_)) => "涌流时贴身，封渠时侧移。闸主收铲时可趁机反击。",
            (Letter, Stage::Done) => "青墨的商船已到，运往赤霞的十二袋水却没了下落。",
            (Cart, Stage::Done) => "货车夹板里藏着半张水图，另一半卷在崖哨的矛杆里。",
            (WaterMap, Stage::Done) => "水图上有两道白线。量水师请你去绿洲查看盐痕。",
            (Oasis, Stage::Done) => "盐痕在上游断了。驼队跟着干渠，找到了北关后的旧闸。",
            (Sluice, Stage::Done) => "十二枚闸钉各归其位。闸机重新转动，闸主也醒了。",
            (Sun, Stage::Done) => "赤霞渠复流。退到阵心四至八米外，可再战日轮闸主。",
            _ => return self.status(q, level),
        }
        .into()
    }

    pub(crate) fn chixia_greeting(&self, npc: Npc) -> &'static str {
        use Npc::*;
        match npc {
            Clerk if self.water_restored() && self.claimed.contains(&Quest::NorthernFire) => {
                "北溟的家书终于又能送到了。"
            }
            Clerk if self.water_restored() => "井水回来了，北行的驿袋却连着三回空返。",
            Clerk if self.claimed.contains(&Quest::Letter) => "来信在我这儿收着。车队有消息了么？",
            Clerk => "青墨镇来的信？快给我看看封泥。",
            Trader if self.water_restored() => "驼背上总算能多驮两匹绸子了。",
            Trader if self.claimed.contains(&Quest::Cart) => "车板里的纸，量水师看过了么？",
            Trader => "十二袋水，连驼铃都没听见就丢了。",
            Ink if self.water_restored() => "水尺上那道旧痕，今早又沾了水。",
            Ink if self.claimed.contains(&Quest::Sluice) => "铜枢转了，怎么渠里还没水？",
            Ink if self.claimed.contains(&Quest::WaterMap) => "看，图上这两条白线通向绿洲。",
            Ink => "纸可以拼回去，水道可没这么容易。",
            Boatman if self.water_restored() => "驼队走了半辈子，这条路终于能歇一歇了。",
            Boatman if self.claimed.contains(&Quest::Oasis) => "骆驼跟着盐味儿，一路走到了北关。",
            Boatman => "进沙海先摸摸水囊，听听响声够不够。",
            Keeper if self.water_restored() => "听见了吗？水正往城里去。",
            Keeper if self.sun_defeated && self.claimed.contains(&Quest::Sluice) => {
                "闸主收了铲，最后一道闸得在这里开。"
            }
            Keeper if self.claimed.contains(&Quest::Sluice) => "闸机响了十二下，有人醒了。",
            Keeper => "三天了，北关的水车一圈也没转。",
            Inn if self.water_restored() => "井里有水了，今日的茶多续一壶。",
            Inn => "一路都是风沙，进来歇歇脚吧。",
            Coach => "过来站桩。身子稳了，再听风声。",
            Smith if self.water_restored() => "闸钉都修好了，炉火还旺。来，看看你的剑。",
            Smith => "一炉火，两手活。先修闸钉，再磨你的剑。",
            Granny if self.water_restored() => "井绳又短了三尺，打水省劲啦！",
            Granny => "井绳都接三回了，这口井还这么深。",
            Herbalist => "风干了口，药可别硬吞。",
            Driver => "赤霞和青墨，车照常走。",
        }
    }

    pub(crate) fn chixia_subject(&self, npc: Npc) -> &'static str {
        use Npc::*;
        match npc {
            Keeper if self.water_restored() => "问问开闸后的水势",
            Keeper => "打听日轮闸主",
            Clerk if self.water_restored() && self.claimed.contains(&Quest::NorthernFire) => {
                "打听北行驿信"
            }
            Clerk if self.water_restored() => "问问北行的空袋",
            Clerk => "核对青墨镇的来信",
            Ink => "问水图和闸机",
            Trader => "查问峡道失货",
            Boatman => "问沙海的两处绿洲",
            Inn => "问迎沙客栈的位置",
            Coach => "请教躲避掷矛的步法",
            Smith => "打听铜枢铸法",
            Granny => "听井边旧事",
            Herbalist => "问沙海备药",
            Driver => "问驿路",
        }
    }

    pub(crate) fn chixia_talk(&self, npc: Npc, level: u16) -> String {
        use Npc::*;
        if let Some(q) = self.ready_at(Chixia, npc) {
            return format!("「{}」有着落了？正好，咱们把这笔账结清。", q.name());
        }
        let line = match npc {
            Clerk if self.water_restored() && self.claimed.contains(&Quest::NorthernFire) => {
                "陆遥捎来口信，军驿复通了。\n这回车上堆满了家书，袋底再没夹过铜羽。"
            }
            Clerk if self.water_restored() => {
                let route = if level < 100 {
                    "到 Lv.100 可乘驿车去北溟关，找他问问。"
                } else {
                    "去北溟关的车就在这儿，归雁驿找陆遥。"
                };
                return format!(
                    "水渠复流那日，北行驿袋第三回空返。\n缝里夹着半片铜羽，陆遥也认不出。\n{route}"
                );
            }
            Clerk => "商船带来一封催单信。货车在西门外覆车坡翻了，药市的陆百川等了三日。",
            Trader if self.water_restored() => "这趟车去青墨，卸了空水囊，能多运两匹绸。",
            Trader if self.claimed.contains(&Quest::Cart) => {
                "水囊空了，车板倒是湿的。迟衡说有张图藏在里面，你去量水台问他。"
            }
            Trader => "车夫只瞧见两道白刃，腰上系着红布。到赤岩峡道找这些人，看看水囊去了哪儿。",
            Ink if self.water_restored() => {
                "上游留下三尺水，余下的都进了城。古人把分水法刻在铜枢上，倒是公平。"
            }
            Ink if self.claimed.contains(&Quest::Sluice) => {
                "十二枚闸钉都归了位。到北关找乌老，他守了半辈子，知道怎么开最后一道闸。"
            }
            Ink if self.claimed.contains(&Quest::Oasis) => {
                "铜枢卫拿了闸钉，得凑齐十二枚。穿过日轮关，沿残渠去找它们。"
            }
            Ink if self.claimed.contains(&Quest::WaterMap) => {
                "图画的是地下水道。去流沙古道找吹箭客，驼队长骆九能辨出他们箭筒上的盐。"
            }
            Ink => "那卷水图缺了半截。峡道的两处高台都有掷矛手，我见过他们拿油纸裹矛杆。",
            Boatman if self.water_restored() => {
                "我带驼队走了一趟新渠。水浅处有鸟，水深处已经看见鱼了。"
            }
            Boatman if self.claimed.contains(&Quest::Oasis) => {
                "西绿洲那道盐痕往北折，尽头就是日轮关。去北边，沿着干渠走。"
            }
            Boatman => "沙图驿以北，两处绿洲的箭筒都结着盐花。带回证词来，我认得哪道渠流过咸水。",
            Keeper if self.water_restored() => {
                "水已到胡杨里。若还想试剑，回铜枢门后，离阵心四至八米唤闸主再战。"
            }
            Keeper if self.claimed.contains(&Quest::Sluice) => {
                "闸主举水印时，贴身躲过涌流。铲刃直落，横着走。决战时用不了归燕诀。"
            }
            Keeper => "石盘廊后头是日轮坛。得先把十二枚铜钉装回闸机，水轮才肯转。",
            Inn => "南边晒沙桥旁就是客栈。若想归燕诀回到这里，需亲自登记。",
            Coach => "看地上的长线。矛尖一抬，横着走两步，莫往后退。",
            Smith => "铜钉上的凹口，一头扣紧闸轮，一头卡在甲士胸前。少一枚都不行。",
            Granny if self.water_restored() => "井里倒映着云。我这把年纪，又能在自家门口洗枣子了。",
            Granny => "小时候从井口往下瞧，总能看见天上的云。如今只看见井底那块石头。",
            Herbalist if level < 80 => "进峡要备好大还丹。八十级往北关去，玉露丸能派上用场。",
            Herbalist => "去北关先把玉露丸放在顺手的位置。闸主直劈收势慢，正好腾手吃药。",
            Driver => "驿车往返两城。到哪一站下车，都不动你在客栈的登记。",
        };
        line.into()
    }
}

pub(super) fn scene_note(q: &Quests, region: Region, name: &str) -> Option<&'static str> {
    Some(match (region, name) {
        (Region::Canyon, "覆车坡") => "车轴从正中折断。车板底下压着一角蜡纸，纸上有水纹。",
        (Region::Canyon, "断水渠") => "渠底留下两条细白线。水囊里倒出的水只渗了半寸。",
        (Region::Canyon, "西崖哨" | "东崖哨") => {
            "矛杆上缠着油纸，边缘恰好能与车板里的残图合上。"
        }
        (Region::Dunes, "沙图驿") => "驿墙上有两条蓝线，绕过骆铃坡，各自通往一处绿洲。",
        (Region::Dunes, "东绿洲") => "白盐沿着吹箭筒的裂口结了一圈。地上有细碎的蹄印。",
        (Region::Dunes, "西绿洲") => "盐痕拐向北方，在一条干渠边断了。渠石上刻着太阳。",
        (Region::Sun, "残渠") => "渠壁有十二处凹槽。铜枢卫胸前的闸钉，粗细正好。",
        (Region::Sun, "闸机") if q.claimed.contains(&Quest::Sluice) => {
            "十二枚铜钉都在转。水轮的声响从铜枢门后传来。"
        }
        (Region::Sun, "闸机") => "闸轮空转，水却过不去。凹槽里沾着一层铜绿。",
        (Region::Sun, "铜枢门") if q.water_restored() => {
            "引水渠已经贯通。离阵心四至八米，可再战日轮闸主。"
        }
        (Region::Sun, "铜枢门") => "闸主举印，贴身避浪。铲刃落下之前，横移避让。",
        _ => return None,
    })
}
