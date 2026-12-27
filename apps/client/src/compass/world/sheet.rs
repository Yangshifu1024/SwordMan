use super::*;
use paper::{ACTIVE, Canvas, DARK, GOLD, INK, JADE, LINE, MUTED, PAPER, RED};

const TEAM: Color = Color::srgb_u8(94, 214, 255);
const TEAM_BG: Color = Color::srgb_u8(16, 86, 120);

fn name(scene: Scene) -> &'static str {
    match scene {
        Scene::Field(r) => r.name(),
        Scene::Court(_) => "演武场",
        Scene::Trial(_, t) => t.name(),
        _ => scene.home().name(),
    }
}

fn button(ui: &mut Canvas, rect: [f32; 4], label: &str, selected: bool, action: Action) {
    let [x, y, w, h] = rect;
    ui.rect(x, y, w, h, if selected { ACTIVE } else { INK });
    ui.frame(x, y, w, h, if selected { JADE } else { LINE });
    ui.center(rect, 14., if selected { PAPER } else { MUTED }, label);
    ui.hit(x, y, w, h, action);
}

fn warp_button(ui: &mut Canvas, y: f32, mate: &WorldMate, next: Option<u64>) {
    let (width, label) = if let Some(id) = next {
        button(ui, [774., y, 48., 36.], "换人", false, Action::NextMate(id));
        (142., format!("传送 {}", mate.name))
    } else {
        (194., format!("传送至 {}", mate.name))
    };
    button(
        ui,
        [628., y, width, 36.],
        &label,
        true,
        Action::Warp(mate.id),
    );
}

impl View {
    pub(super) fn show(&self, ui: &mut Canvas, travel: &Travel, relief: &Relief) {
        let world = self.page.target.is_some();
        let switch = if self.key == KeyCode::Tab {
            "Space"
        } else {
            "Tab"
        };
        let (x, y) = if let Some(p) = self.page.target.and_then(Point::at) {
            ui.base();
            ui.title("山河舆图", &format!("当前位置    {}", name(self.at)));
            ui.image(28., 79., 576., 348., relief.0.clone());
            ui.frame(28., 79., 576., 348., LINE);
            for point in Point::all() {
                self.node(ui, travel, &point);
            }
            self.details(ui, travel, &p);
            ui.text(28., 455., 14., RED, "◆ 当前位置");
            ui.text(114., 455., 14., JADE, "已开通");
            ui.text(174., 455., 14., GOLD, "驿站  ━  驿路");
            ui.text(284., 455., 14., MUTED, "◇ 野外路标");
            if !self.mates.is_empty() {
                ui.text(382., 455., 14., TEAM, "◆ 队友");
            }
            let ok = if self.key == KeyCode::Enter {
                "Space"
            } else {
                "Enter"
            };
            ui.right(
                [442., 449., 394., 30.],
                14.,
                PAPER,
                format!("方向键 选点     {ok} 确认     Backspace 取消"),
            );
            (507., 22.)
        } else {
            let right = self.screen.x / ui.scale - 14.;
            if let Some(p) = Point::at(self.at) {
                let known = travel.known(self.at);
                ui.rect(right - 213., 55., 213., 63., INK.with_alpha(0.95));
                ui.rect(right - 213., 55., 2., 63., if known { JADE } else { GOLD });
                ui.text(right - 201., 63., 15., PAPER, format!("◆  {}", p.name));
                ui.text(
                    right - 201.,
                    90.,
                    13.,
                    if known { JADE } else { GOLD },
                    if travel.is_tour() {
                        "地图巡览   ·   随时传送"
                    } else if known {
                        "已开通   ·   脱战后靠近可传送"
                    } else {
                        "已到访   ·   靠近路标开通"
                    },
                );
            }
            (right - 329., 14.)
        };
        if !matches!(self.at, Scene::Court(_)) {
            button(ui, [x, y, 86., 32.], "区域图", !world, Action::Regional);
            button(
                ui,
                [x + 91., y, 106., 32.],
                &format!("世界图  {switch}"),
                world,
                Action::World,
            );
        }
        button(
            ui,
            [x + 202., y, 127., 32.],
            "收起地图  Esc",
            false,
            Action::Close,
        );
    }

    fn node(&self, ui: &mut Canvas, travel: &Travel, p: &Point) {
        let Vec2 { x, y } = landscape::anchor(p) + vec2(28., 79.);
        let city = p.scene.is_city();
        let selected = self.page.target == Some(p.scene);
        let here = self.at == p.scene;
        let known = travel.known(p.scene);
        let mate_count = self.mates.iter().filter(|m| m.scene == p.scene).count();
        let color = if here {
            RED
        } else if known {
            JADE
        } else {
            MUTED
        };
        let (w, h) = if city { (98., 54.) } else { (88., 30.) };
        let (left, top) = (x - w / 2., y - h / 2.);
        ui.rect(left, top, w, h, if selected { ACTIVE } else { DARK });
        ui.frame(
            left,
            top,
            w,
            h,
            if selected {
                GOLD
            } else if mate_count > 0 && !here {
                TEAM
            } else if city {
                GOLD.with_alpha(0.65)
            } else {
                LINE
            },
        );
        if selected {
            ui.frame(left - 2., top - 2., w + 4., h + 4., GOLD.with_alpha(0.7));
        }
        if city {
            ui.frame(left + 9., top + 11., 11., 11., color);
            if known || here {
                ui.rect(left + 12., top + 14., 5., 5., color);
            }
            ui.center(
                [left + 18., top + 1., w - 20., 29.],
                19.,
                if here { RED } else { GOLD },
                name(p.scene),
            );
            ui.center(
                [left, top + 27., w, 23.],
                13.,
                MUTED,
                format!("Lv.{}–{}", p.grade.0, p.grade.1),
            );
        } else {
            ui.diamond(left + 11., y, 8., color);
            if !known && !here {
                ui.diamond(left + 11., y, 5., DARK);
            }
            ui.center(
                [left + 18., top, w - 19., h],
                14.,
                if selected { PAPER } else { color },
                name(p.scene),
            );
        }
        if mate_count > 0 {
            let bw = if mate_count > 1 { 38. } else { 32. };
            let bx = (left + w - bw).min(602. - bw).max(30.);
            let by = (top - 7.).max(81.);
            ui.rect(bx, by, bw, 15., TEAM_BG);
            ui.frame(bx, by, bw, 15., TEAM);
            let badge = if mate_count > 1 {
                format!("队×{mate_count}")
            } else {
                "队友".into()
            };
            ui.center([bx, by, bw, 15.], 10.5, PAPER, badge);
        }
        ui.hit(left, top, w, h, Action::Select(p.scene));
    }

    fn details(&self, ui: &mut Canvas, travel: &Travel, p: &Point) {
        let city = p.scene.home();
        let gate = city.coach_level();
        let locked = p.scene == Scene::Field(Region::Gorge) && !self.north_open;
        let reason = if self.level < gate {
            Some(format!("Lv.{gate} 可乘车前往{}", city.name()))
        } else if locked {
            Some("交付两条线索后开放北闸".into())
        } else {
            self.blocked.map(str::to_owned)
        };
        let state = if travel.known(p.scene) {
            "已开通"
        } else if travel.visited(p.scene) {
            "已到访 · 靠近路标开通"
        } else if self.level < gate {
            "未达等级"
        } else if p.scene.is_city() {
            "可乘车首访"
        } else {
            "尚未探索"
        };
        let here_mates: Vec<&WorldMate> =
            self.mates.iter().filter(|m| m.scene == p.scene).collect();
        let warp = (self.level >= gate && !locked)
            .then(|| warp_choices(&here_mates, self.page.mate))
            .flatten();
        ui.rect(614., 79., 222., 348., DARK);
        ui.text(628., 89., 13., MUTED, city.title());
        ui.text(628., 112., 23., PAPER, name(p.scene));
        if p.scene == Scene::Field(Region::Empyrean) {
            ui.text(758., 120., 14., JADE, "野外");
        }
        ui.text(628., 151., 15., GOLD, p.name);
        ui.text(628., 175., 14., JADE, state);
        ui.rect(628., 202., 194., 1., LINE);
        let (a, b) = p.grade;
        if let Some(territory) = self.territory {
            ui.right([628., 84., 194., 24.], 13., MUTED, format!("Lv.{a}–{b}"));
            let (name, level, status) = territory.label();
            ui.text(628., 211., 14., GOLD, format!("首领   {name}"));
            ui.text(
                734.,
                211.,
                14.,
                crate::hud::enemy_level_color(self.level, level),
                format!("Lv.{level}"),
            );
            ui.text(786., 211., 14., GOLD, status);
        } else {
            ui.text(628., 211., 14., MUTED, format!("推荐   Lv.{a}–{b}"));
        }
        if self.page.confirm || self.pending {
            ui.text(
                628.,
                238.,
                15.,
                GOLD,
                if self.pending {
                    "正在准备落点…"
                } else {
                    "确认免费传送至此？"
                },
            );
            ui.text(628., 261., 14., PAPER, format!("安全点   {}", city.name()));
        } else {
            let from = if travel.is_tour() {
                format!("巡览直达    {}", p.name)
            } else if self.at.home() != city {
                format!("{}  →  驿车至{}", self.at.home().name(), city.name())
            } else if let Scene::Field(current) = self.at
                && p.scene != self.at
            {
                format!("{}  →  返回{}", current.name(), city.name())
            } else {
                format!("{}   ·   步行至据点", city.name())
            };
            ui.text(628., 237., 14., PAPER, from);
            let route = match p.scene {
                Scene::Field(r) if self.at != p.scene && !travel.is_tour() => {
                    let gate = r.gate();
                    format!("入口  ({:.0}, {:.0})  →  {}", gate.x, gate.y, r.name())
                }
                _ => format!("据点坐标    {:.0}，{:.0}", p.pos.x, p.pos.y),
            };
            ui.text(628., 260., 14., PAPER, route);
        }
        let inn = self.inn.destination().map_or("未知", |(n, _)| n);
        if here_mates.is_empty() {
            ui.text(628., 289., 14., MUTED, format!("归燕诀   ·   {inn}"));
        } else {
            let names = here_mates
                .iter()
                .map(|m| {
                    if m.line != self.line {
                        format!("{}({}线)", m.name, m.line)
                    } else if !m.alive {
                        format!("{}(败)", m.name)
                    } else {
                        m.name.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("、");
            ui.text(628., 280., 12.5, TEAM, format!("队友  {names}"));
            ui.text(628., 299., 12.5, MUTED, format!("归燕诀  ·  {inn}"));
        }
        ui.rect(628., 320., 194., 1., LINE);
        if self.pending {
            ui.center(
                [624., 344., 202., 52.],
                14.,
                MUTED,
                "准备期间可关闭地图取消",
            );
        } else if let Some(reason) = reason {
            if let Some((mate, next)) = warp {
                ui.center([615., 326., 220., 32.], 12.5, MUTED, reason);
                warp_button(ui, 364., mate, next);
            } else {
                ui.center([615., 326., 220., 37.], 13., RED, reason);
                if let Scene::Field(r) = p.scene
                    && self.at.home() == city
                    && self.at != p.scene
                    && !locked
                {
                    let label = if self.mark == Some(r) {
                        "取消入口标记"
                    } else {
                        "在区域图标记入口"
                    };
                    button(ui, [628., 373., 194., 37.], label, true, Action::Mark(r));
                } else {
                    button(
                        ui,
                        [628., 373., 194., 37.],
                        "查看当前区域",
                        false,
                        Action::Regional,
                    );
                }
            }
        } else if self.page.confirm {
            ui.center([623., 328., 204., 34.], 14., MUTED, "保留原有客栈绑定");
            button(ui, [628., 373., 66., 37.], "取消", false, Action::Cancel);
            button(
                ui,
                [700., 373., 122., 37.],
                "确认传送",
                true,
                Action::Confirm,
            );
        } else if let Some((mate, next)) = warp {
            button(
                ui,
                [628., 330., 194., 34.],
                "免费传送",
                false,
                Action::Confirm,
            );
            warp_button(ui, 374., mate, next);
        } else {
            ui.center(
                [623., 328., 204., 34.],
                14.,
                JADE,
                if travel.is_tour() {
                    "地图巡览   ·   随时传送"
                } else {
                    "已脱战   ·   可传送"
                },
            );
            button(
                ui,
                [628., 373., 194., 37.],
                "免费传送",
                true,
                Action::Confirm,
            );
        }
    }
}
