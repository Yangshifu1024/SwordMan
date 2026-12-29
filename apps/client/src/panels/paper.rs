//! A sheet uses 864 × 500 design units. All type and decoration use the
//! same logical scale, including mouse targets, at every window size.
use super::{dialogue, runes};
use crate::{
    inventory::{Item, Product},
    quests::Npc,
    scene::City,
};
use bevy::{
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
};
use std::collections::BTreeMap;

pub const INK: Color = Color::srgb_u8(12, 36, 43);
pub const DARK: Color = Color::srgb_u8(6, 23, 31);
pub const PANEL: Color = Color::srgb_u8(23, 54, 61);
pub const LINE: Color = Color::srgb_u8(61, 89, 88);
pub const GOLD: Color = Color::srgb_u8(242, 200, 132);
pub const JADE: Color = Color::srgb_u8(114, 230, 203);
pub const PAPER: Color = Color::srgb_u8(250, 240, 214);
pub const MUTED: Color = Color::srgb_u8(167, 193, 188);
pub const RED: Color = Color::srgb_u8(255, 142, 114);
pub const ACTIVE: Color = Color::srgb_u8(23, 88, 85);
const BRASS: Color = Color::srgb_u8(151, 124, 79);

#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Navigate(super::Page),
    Dismiss,
    Key(KeyCode),
    Option(usize),
    Adjust(usize),
    Supply(usize, Option<KeyCode>),
    Quick,
    Train(usize),
    Form(super::manual::Selection),
    Inspect(usize),
    TaskChapter(crate::scene::City),
    TaskTab(super::TaskTab),
}

#[derive(Resource)]
pub(super) struct Library {
    pub(super) model: Handle<Image>,
    portraits: BTreeMap<(Npc, City), Handle<Image>>,
    glyphs: [Handle<Image>; 16],
    pub(super) seals: BTreeMap<Product, Handle<Image>>,
}

pub(super) fn load(mut cmd: Commands, mut images: ResMut<Assets<Image>>) {
    cmd.insert_resource(Library {
        model: images.add(super::model::target()),
        portraits: Npc::ALL
            .into_iter()
            .chain([Npc::Driver])
            .flat_map(|npc| City::ALL.into_iter().map(move |city| (npc, city)))
            .filter(|&(n, city)| n != Npc::Driver || city == City::Qingmo)
            .map(|(npc, city)| ((npc, city), images.add(dialogue::art(npc, city))))
            .collect(),
        glyphs: std::array::from_fn(|i| images.add(runes::draw(i))),
        seals: super::SEALS
            .map(|p| (p, images.add(crate::satchel::icons::seal(p))))
            .into(),
    });
}

pub(crate) struct Canvas<'a, 'w> {
    pub children: &'a mut ChildSpawnerCommands<'w>,
    pub scale: f32,
    pub(super) art: &'a Library,
    pub ink: &'a crate::hud::Ink,
    pub icons: &'a crate::satchel::icons::Icons,
    pub skills: &'a crate::hud::Emblems,
}

impl Canvas<'_, '_> {
    fn at(&self, x: f32, y: f32, w: f32, h: f32) -> Node {
        let s = self.scale;
        Node {
            position_type: PositionType::Absolute,
            left: px(x * s),
            top: px(y * s),
            width: px(w * s),
            height: px(h * s),
            ..default()
        }
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        if w <= 0. || h <= 0. {
            return;
        }
        self.children.spawn((
            self.at(x, y, w, h),
            BackgroundColor(color),
            Pickable::IGNORE,
            FocusPolicy::Pass,
        ));
    }
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        self.children.spawn((
            Node {
                border: UiRect::all(px(self.scale)),
                ..self.at(x, y, w, h)
            },
            BorderColor::all(color),
            Pickable::IGNORE,
            FocusPolicy::Pass,
        ));
    }
    pub fn gradient(&mut self, [x, y, w, h]: [f32; 4], from: Color, to: Color, vertical: bool) {
        let colors = vec![from.into(), to.into()];
        let g = if vertical {
            LinearGradient::to_bottom(colors)
        } else {
            LinearGradient::to_right(colors)
        };
        self.children.spawn((
            self.at(x, y, w, h),
            BackgroundGradient(vec![Gradient::Linear(g)]),
            Pickable::IGNORE,
            FocusPolicy::Pass,
        ));
    }
    pub fn diamond(&mut self, x: f32, y: f32, size: f32, color: Color) {
        self.children.spawn((
            self.at(x - size / 2., y - size / 2., size, size),
            UiTransform::from_rotation(Rot2::degrees(45.)),
            BackgroundColor(color),
            Pickable::IGNORE,
            FocusPolicy::Pass,
        ));
    }
    fn label(
        &mut self,
        mut node: Node,
        size: f32,
        color: Color,
        text: String,
        align: JustifyContent,
    ) {
        node.align_items = AlignItems::Center;
        node.justify_content = align;
        let font = if size >= 21. {
            &self.ink.serif
        } else {
            &self.ink.body
        };
        self.children
            .spawn((node, Pickable::IGNORE, FocusPolicy::Pass))
            .with_child((
                Text::new(text),
                TextFont::from_font_size(self.scale * size).with_font(font.clone()),
                TextLayout::no_wrap(),
                TextColor(color),
                Pickable::IGNORE,
                FocusPolicy::Pass,
            ));
    }
    pub fn text(&mut self, x: f32, y: f32, size: f32, color: Color, text: impl Into<String>) {
        self.label(
            Node {
                width: Val::Auto,
                height: Val::Auto,
                ..self.at(x, y, 0., 0.)
            },
            size,
            color,
            text.into(),
            JustifyContent::Start,
        );
    }
    pub fn center(
        &mut self,
        [x, y, w, h]: [f32; 4],
        size: f32,
        color: Color,
        text: impl Into<String>,
    ) {
        self.label(
            self.at(x, y, w, h),
            size,
            color,
            text.into(),
            JustifyContent::Center,
        );
    }
    pub fn right(
        &mut self,
        [x, y, w, h]: [f32; 4],
        size: f32,
        color: Color,
        text: impl Into<String>,
    ) {
        self.label(
            self.at(x, y, w, h),
            size,
            color,
            text.into(),
            JustifyContent::End,
        );
    }
    pub fn key(&mut self, x: f32, y: f32, w: f32, key: &str) {
        self.rect(x, y, w, 22., PANEL);
        self.frame(x, y, w, 22., LINE);
        self.center([x, y, w, 22.], 13., PAPER, key);
    }
    pub fn image(&mut self, x: f32, y: f32, w: f32, h: f32, handle: Handle<Image>) {
        self.children.spawn((
            self.at(x, y, w, h),
            ImageNode::new(handle).with_mode(NodeImageMode::Stretch),
            FocusPolicy::Pass,
            Pickable::IGNORE,
        ));
    }
    pub fn model(&mut self, x: f32, y: f32, size: f32) {
        self.children.spawn((
            self.at(x, y, size, size),
            ImageNode::new(self.art.model.clone()).with_mode(NodeImageMode::Stretch),
            super::spin::SpinArea,
        ));
    }
    pub fn item(&mut self, x: f32, y: f32, size: f32, item: Item) {
        self.image(x, y, size, size, self.icons.0[&Some(item)].clone());
    }
    pub fn portrait(&self, npc: Npc, city: City) -> Handle<Image> {
        let city = if npc == Npc::Driver {
            City::Qingmo
        } else {
            city
        };
        self.art.portraits[&(npc, city)].clone()
    }
    pub fn glyph(&self, i: usize) -> Handle<Image> {
        self.art.glyphs[i].clone()
    }
    pub fn seal(&self, p: Product) -> Handle<Image> {
        self.art.seals[&p].clone()
    }
    pub fn scene(&mut self, x: f32, y: f32, w: f32, h: f32, crop: Rect) {
        let mut image = ImageNode::new(self.ink.dawn.clone()).with_mode(NodeImageMode::Stretch);
        image.rect = Some(crop);
        self.children.spawn((
            self.at(x, y, w, h),
            image,
            Pickable::IGNORE,
            FocusPolicy::Pass,
        ));
    }
    pub fn hit(&mut self, x: f32, y: f32, w: f32, h: f32, action: impl Component) {
        self.children.spawn((
            Node {
                border: UiRect::all(px(1.5 * self.scale)),
                ..self.at(x, y, w, h)
            },
            BorderColor::all(Color::NONE),
            RelativeCursorPosition::default(),
            action,
        ));
    }
    pub fn bar(&mut self, x: f32, y: f32, w: f32, h: f32, value: f32, color: Color) {
        self.rect(x, y, w, h, DARK);
        let f = w * value.clamp(0., 1.);
        if f > 0. {
            self.gradient([x, y, f, h], color.with_alpha(0.56), color, false);
            self.rect(x + f - 1., y, 1., h, PAPER);
        }
    }
    pub(super) fn navigation(
        &mut self,
        active: super::Page,
        settings: &crate::settings::Settings,
        alive: bool,
    ) {
        use super::Page::*;
        for (i, (page, label, binding)) in [
            (Character, "侠客录", 14),
            (Skills, "武功", 18),
            (Training, "气功", 15),
            (Tasks, "任务", 16),
            (Bag, "行囊", 13),
        ]
        .into_iter()
        .enumerate()
        {
            let x = i as f32 * 144.;
            let selected = page == active;
            let enabled = alive || page != Training;
            let ink = if selected {
                DARK
            } else if enabled {
                PAPER
            } else {
                MUTED
            };
            self.gradient(
                [x, -40., 141., 38.],
                if selected { GOLD } else { PANEL },
                if selected { PAPER } else { DARK },
                true,
            );
            self.center(
                [x, -40., 141., 38.],
                15.,
                ink,
                format!("{label}   {}", settings.key_label(binding)),
            );
            if selected {
                self.rect(x, -4., 141., 2., JADE);
            } else if enabled {
                self.hit(x, -40., 141., 38., Action::Navigate(page));
            }
        }
        self.rect(720., -40., 144., 38., DARK);
        self.center([720., -40., 144., 38.], 15., GOLD, "×    关闭");
        self.hit(720., -40., 144., 38., Action::Dismiss);
    }
    pub fn base(&mut self) {
        for i in 1..=4 {
            let r = i as f32 * 2.;
            self.frame(
                -r,
                -r + 3.,
                864. + r * 2.,
                500. + r * 2.,
                Color::srgba_u8(1, 10, 15, 72),
            );
        }
        self.gradient(
            [0., 0., 864., 500.],
            Color::srgb_u8(16, 46, 54),
            Color::srgb_u8(7, 25, 33),
            true,
        );
        // A low, misted mountain ridge and four stepped brass brackets.
        self.scene(0., 0., 864., 69., Rect::new(16., 183., 1118., 271.));
        self.gradient(
            [0., 0., 864., 70.],
            Color::srgba_u8(8, 38, 44, 153),
            INK,
            true,
        );
        self.frame(0., 0., 864., 500., BRASS);
        self.frame(5., 5., 854., 490., Color::srgba_u8(162, 146, 105, 82));
        for (x, dx) in [(6_f32, 1_f32), (858., -1.)] {
            for (y, dy) in [(6_f32, 1_f32), (494., -1.)] {
                self.rect(x.min(x + 30. * dx), y, 30., 1., GOLD);
                self.rect(x, y.min(y + 30. * dy), 1., 30., GOLD);
                self.diamond(x + 5. * dx, y + 5. * dy, 4., GOLD);
            }
        }
    }
    pub fn title(&mut self, name: &str, sub: &str) {
        self.diamond(40., 39., 18., GOLD);
        self.diamond(40., 39., 15., INK);
        self.diamond(40., 39., 9., JADE);
        self.diamond(40., 39., 4., DARK);
        self.text(65., 20., 29., PAPER, name);
        self.text(213., 32., 14., MUTED, sub);
        self.rect(28., 68., 808., 1., LINE);
        self.rect(28., 68., 151., 1., GOLD);
        self.diamond(179., 68., 4., GOLD);
        self.gradient([7., 440., 850., 53.], DARK, INK, false);
        self.rect(28., 439., 808., 1., LINE);
    }
    pub fn close(&mut self) {
        self.rect(731., 448., 106., 38., PANEL);
        self.frame(731., 448., 106., 38., LINE);
        self.key(741., 456., 39., "Esc");
        self.text(792., 458., 15., MUTED, "返回");
        self.hit(731., 448., 106., 38., Action::Key(KeyCode::Escape));
    }
    pub fn primary(&mut self, x: f32, y: f32, w: f32, caption: &str) {
        self.gradient(
            [x, y, w, 38.],
            Color::srgb_u8(226, 166, 82),
            Color::srgb_u8(255, 226, 163),
            false,
        );
        self.frame(
            x + 3.,
            y + 3.,
            w - 6.,
            32.,
            Color::srgba_u8(103, 61, 28, 145),
        );
        self.center([x, y, w, 38.], 16., DARK, caption);
        self.hit(x, y, w, 38., Action::Key(KeyCode::Enter));
    }
}
