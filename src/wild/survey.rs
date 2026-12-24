//! Offline site authoring. Use the actual collision/ramp/channel tests rather
//! than a second drawing of the map. No part of this module ships in the game.
use crate::{
    auto::navigation,
    residents::{DRIVER, FERRY},
    scene::{Region, Scene},
    terrain,
    waypoints::Point,
};
use bevy::prelude::*;
use std::{collections::VecDeque, fmt::Write as _, fs};

const WIDTH: usize = 210;
const CELLS: usize = WIDTH * 240;

fn at(i: usize) -> Vec2 {
    vec2((i % WIDTH) as f32 - 104.5, (i / WIDTH) as f32 + 0.5)
}
fn index(p: Vec2) -> usize {
    p.y as usize * WIDTH + (p.x + 105.) as usize
}

fn spec(r: Region) -> (usize, u16, Vec2) {
    use Region::*;
    // Target count, fixed reference patrol, preferred side of the leader court.
    match r {
        Chama => (36, 7, vec2(78., 68.)),
        Pine => (33, 20, vec2(-68., 196.)),
        Reed => (35, 23, vec2(69., 214.)),
        Gorge => (31, 38, vec2(76., 177.)),
        Canyon => (33, 60, vec2(75., 204.)),
        Dunes => (38, 74, vec2(-81., 193.)),
        Sun => (31, 90, vec2(-76., 143.)),
        Frost => (39, 108, vec2(70., 174.)),
        Lake => (37, 117, vec2(67., 215.)),
        Mine => (38, 128, vec2(-67., 201.)),
        Ridge => (41, 137, vec2(72., 191.)),
        Palace => (35, 145, vec2(-72., 155.)),
        Skyway => (31, 158, vec2(-81., 172.)),
        Stars => (31, 168, vec2(-81., 172.)),
        Tombs => (31, 178, vec2(-81., 172.)),
        Citadel => (31, 188, vec2(-81., 172.)),
        Empyrean => (31, 195, vec2(-81., 172.)),
    }
}

const CHAMA: [&str; 8] = [
    "断辕坡",
    "云脚茶田",
    "歇马棚",
    "古道松林",
    "响石桥岸",
    "芦花浅滩岸",
    "落铃驿外围",
    "落铃驿内院",
];
const BANDS: [&str; 6] = ["北西", "北东", "中西", "中东", "南西", "南东"];
const BANKS: [&str; 4] = ["北岸西", "北岸东", "南岸西", "南岸东"];

fn zone(r: Region, p: Vec2) -> usize {
    let Vec2 { x, y } = p;
    match r {
        Region::Chama if y >= 150. => {
            if y >= 182. && (x - 5.).abs() < 40. {
                7
            } else {
                6
            }
        }
        Region::Chama if y >= 109. => 4 + usize::from(x > 10.),
        Region::Chama if x < -42. && y < 87. => 1,
        Region::Chama if x < 2. && y < 70. => 0,
        Region::Chama if x < 25. && (x < 2. || y >= 66.) => 2,
        Region::Chama => 3,
        Region::Reed | Region::Lake => 2 * usize::from(y >= 103.) + usize::from(x >= 0.),
        _ => {
            let end = if r.boss_home().is_some() { 196. } else { 240. };
            2 * ((y - 18.) * 3. / (end - 18.)) as usize + usize::from(x >= 0.)
        }
    }
}

fn routes_distance(r: Region, p: Vec2) -> f32 {
    terrain::routes(r)
        .iter()
        .flat_map(|(line, _)| line.windows(2))
        .map(|segment| {
            let d = segment[1] - segment[0];
            p.distance(
                segment[0] + d * ((p - segment[0]).dot(d) / d.length_squared()).clamp(0., 1.),
            )
        })
        .fold(f32::MAX, f32::min)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Terrain,
    Isolated,
    Approach,
    Crossing,
    Court,
    Narrow,
    Open,
}

struct Survey {
    r: Region,
    mark: Vec2,
    links: Vec<u8>,
    cells: Vec<Use>,
    leader: Vec2,
}

// Four-way paths, with a capsule and slope check every quarter metre.
// Build each edge once. Movement between banks must use a real crossing.
const DELTA: [isize; 4] = [1, WIDTH as isize, -1, -(WIDTH as isize)];
fn distances(links: &[u8], sources: impl Iterator<Item = usize>) -> Vec<u16> {
    let mut q = VecDeque::new();
    let mut d = vec![u16::MAX; CELLS];
    for i in sources {
        d[i] = 0;
        q.push_back(i);
    }
    while let Some(i) = q.pop_front() {
        for (bit, delta) in DELTA.iter().enumerate() {
            if links[i] & (1 << bit) == 0 {
                continue;
            }
            let j = i.wrapping_add_signed(*delta);
            if d[j] == u16::MAX {
                d[j] = d[i] + 1;
                q.push_back(j);
            }
        }
    }
    d
}

impl Survey {
    fn new(r: Region) -> Self {
        let mut links = vec![0; CELLS];
        let scene = Scene::Field(r);
        for i in 0..CELLS {
            for (bit, &delta) in DELTA[..2].iter().enumerate() {
                let j = i + delta as usize;
                if j < CELLS
                    && at(i).distance_squared(at(j)) == 1.
                    && r.walkable(at(i))
                    && navigation::passable(scene, at(i), at(j))
                {
                    links[i] |= 1 << bit;
                    links[j] |= 4 << bit;
                }
            }
        }
        let reach = distances(&links, std::iter::once(index(r.entry())));
        let mut s = Self {
            r,
            mark: Point::at(scene).unwrap().pos,
            links,
            cells: vec![Use::Open; CELLS],
            leader: Vec2::splat(999.),
        };
        for (i, &steps) in reach.iter().enumerate() {
            let p = at(i);
            s.cells[i] = if !r.walkable(p) {
                Use::Terrain
            } else if steps == u16::MAX {
                Use::Isolated
            } else {
                s.allowed(p)
            };
        }
        s
    }

    fn allowed(&self, p: Vec2) -> Use {
        let r = self.r;
        if p.y < 18.
            || p.distance(self.mark) < 14.
            || r == Region::Chama && (p.y >= 214. || p.distance(DRIVER) < 10.)
            || r == Region::Reed && p.distance(FERRY) < 10.
        {
            return Use::Approach;
        }
        if !r.spawnable(p)
            || !terrain::same_bank(r, p, p)
            || terrain::crossing(r, p)
            || r == Region::Chama && (144. ..=156.).contains(&p.y)
        {
            return Use::Crossing;
        }
        if p.distance(self.leader) < 14. || r.boss_home().is_some_and(|b| p.y >= b.y - 26.) {
            return Use::Court;
        }
        // At least five directions permit a two-metre melee approach with
        // line of sight. Reject isolated pockets and one-cell corridors.
        let mut open = 0;
        for d in [
            Vec2::X,
            Vec2::Y,
            Vec2::ONE.normalize(),
            vec2(1., -1.).normalize(),
        ] {
            for sign in [-1., 1.] {
                let q = p + d * (2. * sign);
                if r.clear_line(p, q)
                    && r.spawnable(q)
                    && r.spawnable(p.midpoint(q))
                    && terrain::perch(r, p) == terrain::perch(r, q)
                {
                    open += 1;
                }
            }
        }
        if open < 5 { Use::Narrow } else { Use::Open }
    }

    fn leader(&mut self, anchors: &[Anchor]) {
        let r = self.r;
        let bias = spec(r).2;
        let mut best = f32::MIN;
        for i in 0..CELLS {
            let p = at(i);
            if self.cells[i] != Use::Open
                || p.x.abs() > 89.
                || !(42. ..224.).contains(&p.y)
                || p.distance(bias) > 65.
                || terrain::perch(r, p)
                || routes_distance(r, p) < 16.
                || anchors.iter().any(|a| p.distance(a.pos) < 30.)
                || r.boss_home().is_some_and(|b| p.y > b.y - 42.)
                || !terrain::same_bank(r, p, p + Vec2::Y * 15.)
                || !terrain::same_bank(r, p, p - Vec2::Y * 15.)
            {
                continue;
            }
            let mut petals = 0;
            let mut ring = 0;
            for k in 0..24 {
                let ray = Vec2::from_angle(std::f32::consts::TAU * k as f32 / 24.);
                for d in [4., 8., 12.] {
                    let q = p + ray * d;
                    if !r.clear_line(p, q) || !navigation::passable(Scene::Field(r), p, q) {
                        break;
                    }
                    petals += 1;
                    if d == 4. {
                        ring += 1;
                    }
                }
            }
            if ring < 23 {
                continue;
            }
            let score = petals as f32 - p.distance(bias) * 0.25;
            if score > best {
                best = score;
                self.leader = p;
            }
        }
        assert!(best > f32::MIN, "{r:?}: no leader court");
        for i in 0..CELLS {
            if self.cells[i] == Use::Open && at(i).distance(self.leader) < 14. {
                self.cells[i] = Use::Court;
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Anchor {
    pos: Vec2,
    elite: bool,
    priority: bool,
}
fn anchors(r: Region) -> Vec<Anchor> {
    let mut v = Vec::new();
    if r == Region::Chama {
        for (x, z) in [(-78., 61.), (59., 89.), (5., 208.)] {
            v.push(Anchor {
                pos: vec2(x, z),
                elite: true,
                priority: true,
            });
        }
        for (x, z) in [
            (-20., 50.),
            (7., 104.),
            (-9., 65.),
            (-32., 41.),
            (-34., 68.),
            (-52., 81.),
            (15., 90.),
            (-25., 135.),
            (65., 128.),
            (5., 184.),
            (-8., 174.),
            (27., 178.),
            (-22., 200.),
            (32., 200.),
            (-18., 174.),
            (-20., 95.),
            (-56., 59.),
            (-68., 72.),
            (2., 77.),
            (39., 73.),
            (47., 88.),
            (38., 104.),
            (-17., 120.),
            (-35., 127.),
            (53., 118.),
            (77., 134.),
        ] {
            v.push(Anchor {
                pos: vec2(x, z),
                elite: false,
                priority: z == 50. || z == 104. && x == 7.,
            });
        }
    } else {
        for c in terrain::camps(r).unwrap() {
            if Some(c.center) == r.boss_home() {
                continue;
            }
            v.push(Anchor {
                pos: c.center,
                elite: c.count == 1,
                priority: c.count == 1
                    || c.level == spec(r).1
                    || c.level == r.levels().0
                    || terrain::perch(r, c.center)
                    || matches!((r, c.level), (Region::Sun, 96) | (Region::Palace, 150)),
            });
        }
        v.sort_by_key(|a| (!a.elite, !a.priority));
    }
    v
}

#[derive(Clone, Copy, Debug)]
struct Group {
    center: Vec2,
    zone: usize,
    elite: bool,
    points: [Vec2; 8],
}
impl Survey {
    fn valid(&self, p: Vec2, center: Vec2) -> bool {
        let r = self.r;
        let z = zone(r, center);
        p.x.abs() < 104.
            && p.y < 239.
            && self.cells[index(p)] != Use::Isolated
            && self.allowed(p) == Use::Open
            && terrain::perch(r, p) == terrain::perch(r, center)
            && (r != Region::Chama
                || match z {
                    0 | 1 => p.y < 87.,
                    2..=5 => p.y < 144.,
                    _ => p.y >= 156.,
                })
            && r.clear_line(center, p)
            && navigation::passable(Scene::Field(r), center, p)
            && ![Vec2::Y, Vec2::NEG_Y]
                .iter()
                .any(|d| terrain::crossing(r, p + *d * 9.))
    }

    fn formation(&self, p: Vec2, elite: bool) -> Option<Group> {
        if p.distance(self.leader) < 28. || !self.valid(p, p) {
            return None;
        }
        let z = zone(self.r, p);
        let mut points = [p; 8];
        // Prefer a staggered ring. Fall back to nearby free slots on the
        // same surface. A sentry post must remain fully accessible by ramp.
        let mut n = usize::from(elite);
        for &(x, y) in &[
            (4, 0),
            (3, 3),
            (0, 4),
            (-3, 3),
            (-4, 0),
            (-3, -3),
            (0, -4),
            (3, -3),
            (2, 0),
            (0, -2),
            (-2, 0),
            (0, 2),
            (2, -2),
            (2, 2),
            (-2, 2),
            (-2, -2),
            (4, 2),
            (2, 4),
            (-2, 4),
            (-4, 2),
            (-4, -2),
            (-2, -4),
            (2, -4),
            (4, -2),
        ] {
            let q = p + vec2(x as f32, y as f32);
            if points[..n].iter().all(|a| a.distance_squared(q) >= 4.) && self.valid(q, p) {
                points[n] = q;
                n += 1;
                if n == 8 {
                    return Some(Group {
                        center: p,
                        zone: z,
                        elite,
                        points,
                    });
                }
            }
        }
        None
    }
    fn budget(&self) -> (Vec<usize>, Vec<usize>) {
        let mut size = vec![
            0;
            match self.r {
                Region::Chama => 8,
                Region::Reed | Region::Lake => 4,
                _ => 6,
            }
        ];
        for (i, &cell) in self.cells.iter().enumerate() {
            if cell == Use::Open {
                size[zone(self.r, at(i))] += 1;
            }
        }
        let goal = spec(self.r).0;
        let sum: usize = size.iter().sum();
        let mut quota: Vec<_> = size.iter().map(|s| s * goal / sum).collect();
        let mut order: Vec<_> = (0..size.len()).collect();
        order.sort_by_key(|&z| std::cmp::Reverse(size[z] * goal % sum));
        for &z in &order[..goal - quota.iter().sum::<usize>()] {
            quota[z] += 1;
        }
        (size, quota)
    }
    fn layout(&self, anchors: &[Anchor], budget: &[usize]) -> Vec<Group> {
        let r = self.r;
        let mut remaining = if r == Region::Chama {
            vec![4, 5, 4, 6, 3, 5, 5, 4]
        } else {
            budget.to_vec()
        };
        let mut groups = Vec::<Group>::new();
        let mut candidates = Vec::new();
        for y in (24..235).step_by(2) {
            for x in (-98..=98).step_by(2) {
                let p = vec2(x as f32, y as f32);
                if let Some(g) = self.formation(p, false) {
                    candidates.push(g);
                }
            }
        }
        println!(
            "{r:?} leader={:?} candidates={} quota={remaining:?}",
            self.leader,
            candidates.len()
        );
        let fits = |groups: &[Group], p: Vec2, elite: bool| {
            groups
                .iter()
                .all(|g| g.center.distance(p) >= if elite || g.elite { 24. } else { 18. })
        };
        for a in anchors {
            let mut best = None;
            let mut gap = if a.elite { 0.1 } else { 8.1 };
            for dz in -8..=8 {
                for dx in -8..=8 {
                    let p = a.pos + vec2(dx as f32, dz as f32);
                    if p.distance(a.pos) >= gap
                        || !fits(&groups, p, a.elite)
                        || terrain::perch(r, p) != terrain::perch(r, a.pos)
                        || remaining[zone(r, p)] == 0
                        || r == Region::Chama && zone(r, p) != zone(r, a.pos)
                    {
                        continue;
                    }
                    if let Some(g) = self.formation(p, a.elite) {
                        gap = p.distance(a.pos);
                        best = Some(g);
                    }
                }
            }
            if let Some(g) = best {
                remaining[g.zone] -= 1;
                groups.push(g);
            } else {
                assert!(!a.priority, "missing {r:?} {a:?}");
            }
        }
        let mut elite = if matches!(r, Region::Chama | Region::Gorge) {
            6
        } else {
            2
        };
        for z in 0..remaining.len() {
            while remaining[z] > 0 {
                let Some(g) = candidates
                    .iter()
                    .filter(|g| g.zone == z && fits(&groups, g.center, false))
                    .max_by_key(|g| {
                        let gap = groups
                            .iter()
                            .map(|a| a.center.distance(g.center))
                            .fold(f32::MAX, f32::min);
                        let edge = (105. - g.center.x.abs())
                            .min(240. - g.center.y)
                            .min(g.center.y - 18.);
                        (gap.min(gap * 0.32 + edge * 1.05) * 100.) as i32
                    })
                else {
                    panic!("{r:?} not enough room in zone {z}, {remaining:?}")
                };
                remaining[z] -= 1;
                groups.push(*g);
            }
        }
        let mut order: Vec<_> = (0..groups.len()).collect();
        order.sort_by_key(|&i| {
            let p = groups[i].center;
            let elite_gap = groups
                .iter()
                .filter(|g| g.elite)
                .map(|g| g.center.distance(p))
                .fold(f32::MAX, f32::min);
            std::cmp::Reverse((routes_distance(r, p).min(40.) + 0.5 * elite_gap.min(55.)) as u32)
        });
        for i in order {
            if elite == 0 {
                break;
            }
            let p = groups[i].center;
            if groups[i].elite
                || r == Region::Chama && groups[i].zone == 0
                || anchors.iter().any(|a| p.distance(a.pos) < 18.)
                || p.y < 35.
                || groups
                    .iter()
                    .enumerate()
                    .any(|(j, g)| i != j && p.distance(g.center) < 24.)
            {
                continue;
            }
            if let Some(g) = self.formation(p, true) {
                groups[i] = g;
                elite -= 1;
            }
        }
        assert_eq!(elite, 0, "{r:?} shortage");
        groups.sort_by_key(|g| (g.zone, g.elite));
        groups
    }
}

const HEADER: &str = r#"//! Fixed local metres. Generated by wild::survey::author (offline only).
use crate::scene::Region;
use bevy::prelude::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Site {
    pub id: u16,
    pub zone: u8,
    pub elite: bool,
    pub center: Vec2,
    pub points: [Vec2; 8],
}

const fn site(id: u16, zone: u8, elite: bool, x: i16, z: i16, offsets: [(i8, i8); 8]) -> Site {
    let center = vec2(x as f32, z as f32);
    let mut points = [center; 8];
    let mut i = 0;
    while i < 8 {
        points[i] = vec2(
            center.x + offsets[i].0 as f32,
            center.y + offsets[i].1 as f32,
        );
        i += 1;
    }
    Site {
        id,
        zone,
        elite,
        center,
        points,
    }
}

"#;

fn data(rows: &[(Survey, Vec<Group>)]) -> String {
    let mut s = String::from(HEADER);
    writeln!(
        s,
        "pub(crate) fn leader(r: Region) -> Vec2 {{\n    match r {{"
    )
    .unwrap();
    for (map, _) in rows {
        writeln!(
            s,
            "        Region::{:?} => vec2({}, {}),",
            map.r, map.leader.x, map.leader.y
        )
        .unwrap();
    }
    writeln!(
        s,
        "    }}\n}}\n\npub(crate) fn camps(r: Region) -> &'static [Site] {{\n    match r {{"
    )
    .unwrap();
    for (map, _) in rows {
        writeln!(
            s,
            "        Region::{:?} => &{},",
            map.r,
            format!("{:?}", map.r).to_uppercase()
        )
        .unwrap();
    }
    writeln!(s, "    }}\n}}").unwrap();
    for (map, groups) in rows {
        writeln!(
            s,
            "\n#[rustfmt::skip]\nconst {}: [Site; {}] = [",
            format!("{:?}", map.r).to_uppercase(),
            groups.len()
        )
        .unwrap();
        for (id, g) in groups.iter().enumerate() {
            let offsets = g
                .points
                .map(|p| ((p.x - g.center.x) as i8, (p.y - g.center.y) as i8));
            writeln!(
                s,
                "    site({id}, {}, {}, {}, {}, {:?}),",
                g.zone, g.elite, g.center.x, g.center.y, offsets
            )
            .unwrap();
        }
        writeln!(s, "];").unwrap();
    }
    s
}

fn chart(svg: &mut String, seq: usize, map: &Survey, groups: &[Group], d: &[u16]) {
    let colors = [
        "#1b2632", "#344657", "#657361", "#b1b2a7", "#0d7772", "#408c7e", "#7ba28b", "#c89153",
    ];
    writeln!(svg,"<g transform=\"translate({}, {})\"><text x=\"0\" y=\"-7\" fill=\"#ebdebf\" font-size=\"12\">{} · {} 组</text>",15+seq%4*228,38+seq/4*276,map.r.name(),groups.len()).unwrap();
    let mut paths: [String; 8] = Default::default();
    for z in (0..240).step_by(5) {
        for x in (0..210).step_by(5) {
            let mut votes = [0; 8];
            for j in z..z + 5 {
                for i in j * WIDTH + x..j * WIDTH + x + 5 {
                    let k = match map.cells[i] {
                        Use::Terrain | Use::Isolated => 0,
                        Use::Narrow => 1,
                        Use::Approach | Use::Court => 2,
                        Use::Crossing => 3,
                        Use::Open => 4 + usize::from((d[i] / 10).min(3)),
                    };
                    votes[k] += 1;
                }
            }
            let color = (0..8).max_by_key(|&k| votes[k]).unwrap();
            write!(paths[color], "M{x} {z}h5v5h-5z").unwrap();
        }
    }
    for (path, color) in paths.iter().zip(colors) {
        writeln!(svg, "<path fill=\"{color}\" d=\"{path}\"/>").unwrap();
    }
    for g in groups {
        let color = if g.elite { "#ff954c" } else { "#e2f4de" };
        writeln!(
            svg,
            "<circle cx=\"{}\" cy=\"{}\" r=\"2.5\" fill=\"{color}\"/>",
            105. + g.center.x,
            g.center.y
        )
        .unwrap();
    }
    for (p, color) in [
        (Some(map.leader), "#ff525f"),
        (map.r.boss_home(), "#bab2ff"),
    ] {
        if let Some(p) = p {
            writeln!(svg,"<circle cx=\"{}\" cy=\"{}\" r=\"14\" stroke=\"{color}\" stroke-width=\"2\" fill=\"none\"/>",105.+p.x,p.y).unwrap();
        }
    }
    svg.push_str("</g>\n");
}

fn report(rows: &[(Survey, Vec<Group>)]) -> (String, String) {
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 924 848"><rect width="924" height="848" fill="#10202e"/>"##,
    );
    let mut body = String::from(
        "# 十二野区一米网格测量\n\n[候选布点热图](survey.svg) · [固定八点](../../src/wild/sites.rs) · [制作期工具](../../src/wild/survey.rs)\n\n以 7f54f50 地形、旧营地与巡猎路线为基准。每图 210 × 240 个一米格取中心，按角色碰撞、可走面及每 0.25 米坡度检查建立四向连通图。从入图点广搜排除孤岛。禁刷区按下表顺序互斥计数。入口南向 18 米内、路标 14 米、马夫和渡船 10 米内不布点。排除过水通道、坡面、栈道及章末整备区，另为野外首领预留 14 米。八方向至少五向能直接看见并接近两米外目标，才计入有效面积。\n\n|地图|障碍|不可达|安全区|通道|首领区|狭窄|有效 m²|组/千 m²|中心最近 m|步行 P95/最远 m|野外首领 X,Z|\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n",
    );
    let mut zones = String::from(
        "\n## 分区\n\n白芦渡和冰镜湖沿主河分岸，其余按南北三段和东西两侧统计，茶马古道单列八个任务分区。按面积最大余数法分配，茶马古道按剧情与八区既定配额覆盖该建议，保留马夫与铁辕的安全间隔。\n\n|地图|分区|面积 m²|面积配额|实放|组/千 m²|\n|---|---|---:|---:|---:|---:|\n",
    );
    for (seq, (map, groups)) in rows.iter().enumerate() {
        let r = map.r;
        let (area, quota) = map.budget();
        let labels: &[&str] = match r {
            Region::Chama => &CHAMA,
            Region::Reed | Region::Lake => &BANKS,
            _ => &BANDS,
        };
        for (z, n) in area.iter().enumerate() {
            let placed = groups.iter().filter(|g| g.zone == z).count();
            writeln!(
                zones,
                "|{}|{}|{}|{}|{}|{:.2}|",
                r.name(),
                labels[z],
                n,
                quota[z],
                placed,
                1000. * placed as f32 / *n as f32
            )
            .unwrap();
        }
        let mut stats = [0; 7];
        for &cell in &map.cells {
            stats[cell as usize] += 1;
        }
        let mut minimum = f32::MAX;
        for (i, g) in groups.iter().enumerate() {
            for b in &groups[..i] {
                minimum = minimum.min(g.center.distance(b.center));
            }
        }
        let d = distances(&map.links, groups.iter().map(|g| index(g.center)));
        chart(&mut svg, seq, map, groups, &d);
        let mut walk: Vec<_> = d
            .into_iter()
            .zip(&map.cells)
            .filter_map(|(v, &c)| (c == Use::Open).then_some(v))
            .collect();
        walk.sort_unstable();
        assert!(walk.last() != Some(&u16::MAX));
        write!(body, "|{}|", r.name()).unwrap();
        for n in stats {
            write!(body, "{n}|").unwrap();
        }
        writeln!(
            body,
            "{:.2}|{minimum:.1}|{}/{}|{}, {}|",
            1000. * groups.len() as f32 / walk.len() as f32,
            walk[walk.len() * 95 / 100],
            walk.last().unwrap(),
            map.leader.x,
            map.leader.y
        )
        .unwrap();
    }
    body.push_str("\n![十二野区热图](survey.svg)\n\n热图每五米取多数色。深灰为障碍及狭地，灰绿为禁刷区，浅灰为过水或架高通道。按四向步行至最近营地中心的距离，0～9 米为深青，10～19 米为青绿，20～29 米为浅绿，30 米起为赭黄。白点为普通组，橙点为精英组，红圈和紫圈分别为野外与章末领地。步行统计仅计地形，不计怪物动态追击和玩家跳跃。\n\n固定营地优先保留剧情精英、参考练级点、两座崖哨和主路战斗位置。第二轮按分区最远点采样补足空地，普通组中心至少相隔 18 米，涉及精英组至少 24 米，野外首领与所有组至少相隔 28 米。组内各出生点通过真实出生面、视线和归位检查。\n\n运行 `cargo test --release wild::survey::author -- --ignored` 在 `target/field-survey/` 生成测量表、热图与候选坐标。复核差异后方可替换固定数据。\n");
    body.push_str(&zones);
    svg.push_str("</svg>\n");
    (body, svg)
}

#[test]
#[ignore = "Offline authoring"]
fn author() {
    let mut rows = Vec::new();
    for r in Region::ALL {
        let mut survey = Survey::new(r);
        let anchors = anchors(r);
        survey.leader(&anchors);
        let (_, budget) = survey.budget();
        let groups = survey.layout(&anchors, &budget);
        rows.push((survey, groups));
    }
    let (body, svg) = report(&rows);
    fs::create_dir_all("target/field-survey").unwrap();
    fs::write("target/field-survey/survey.md", body).unwrap();
    fs::write("target/field-survey/survey.svg", svg).unwrap();
    fs::write("target/field-survey/sites.rs", data(&rows)).unwrap();
}
