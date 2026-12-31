use super::*;
impl Console {
    pub(super) fn panels(&self, cx: &mut Context<Self>) -> Div {
        let mut main = v_flex().gap_3().flex_none();
        if self.tab == 5 {
            let mut selector = h_flex()
                .gap_2()
                .items_center()
                .child(button(cx, "back-line", "‹", false, |this, _, cx| {
                    this.change_line(-1, cx)
                }))
                .child(format!("第 {} 线", self.line))
                .child(button(cx, "forward-line", "›", false, |this, _, cx| {
                    this.change_line(1, cx)
                }));
            let scenes = self
                .rows
                .iter()
                .filter_map(|row| row["场景"].as_str())
                .collect::<std::collections::BTreeSet<_>>();
            let selected = if scenes.contains(self.scene.as_str()) {
                Some(self.scene.as_str())
            } else {
                scenes.first().copied()
            };
            for (i, scene) in scenes.into_iter().enumerate() {
                let title = scene.to_owned();
                selector = selector.child(button(
                    cx,
                    ("scene", i),
                    presentation::label(&title).to_string(),
                    Some(scene) == selected,
                    move |this, _, _| {
                        this.scene = title.clone();
                        this.page = 0;
                        this.desk.facets[5] = None;
                        this.selected = Value::Null
                    },
                ));
            }
            let mut map = div()
                .relative()
                .h(px(230.))
                .w_full()
                .flex_none()
                .bg(rgb(0x102a31))
                .rounded_lg()
                .overflow_hidden();
            for i in 1..12 {
                map = map.child(
                    div()
                        .absolute()
                        .left(relative(i as f32 / 12.))
                        .h_full()
                        .w(px(1.))
                        .bg(rgb(0x193940)),
                )
            }
            for i in 1..6 {
                map = map.child(
                    div()
                        .absolute()
                        .top(relative(i as f32 / 6.))
                        .w_full()
                        .h(px(1.))
                        .bg(rgb(0x193940)),
                )
            }
            if selected.is_none() {
                map = map.child(
                    div()
                        .p_4()
                        .text_color(rgb(0xb3d6dc))
                        .child("等待本线场景数据"),
                )
            }
            let visible = self
                .rows
                .iter()
                .filter(|r| r["场景"].as_str() == selected)
                .collect::<Vec<_>>();
            let coordinate = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.0) as f32;
            let range = |k: &str| {
                visible
                    .iter()
                    .map(|v| coordinate(v, k))
                    .fold((-10_f32, 10_f32), |(min, max), x| (min.min(x), max.max(x)))
            };
            let (left, right) = range("X");
            let (top, bottom) = range("Z");
            for (i, actor) in visible.into_iter().enumerate() {
                let x = 0.04 + 0.91 * (coordinate(actor, "X") - left) / (right - left);
                let y = 0.12 + 0.76 * (coordinate(actor, "Z") - top) / (bottom - top);
                let (color, size) = match actor["类型"].as_str() {
                    Some("玩家") => (0x62ecc7, 10.),
                    Some("首领") => (0xffc477, 14.),
                    _ => (0xe88780, 6.),
                };
                let row = actor.clone();
                if size >= 10. {
                    map = map.child(
                        div()
                            .absolute()
                            .top(relative(y - 0.1))
                            .left(relative(x.min(0.8)))
                            .text_xs()
                            .text_color(rgb(color))
                            .child(format!(
                                "{}　{}/{}",
                                row_name(actor),
                                text(&actor["气血"]),
                                text(&actor["上限"])
                            )),
                    )
                }
                map = map.child(
                    div()
                        .id(("point", i))
                        .absolute()
                        .left(relative(x))
                        .top(relative(y))
                        .rounded_full()
                        .size(px(size))
                        .bg(rgb(color))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected = row.clone();
                            this.show_detail("地图标记", row.clone());
                            cx.notify();
                        })),
                );
            }
            main=main.child(div().id("scenes").overflow_x_scroll().flex_none().child(selector)).child(map)
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child("青色 玩家      红色 怪物      金色 首领      ·      点击标记查看位置与气血"));
        }
        if self.tab == 9 {
            main = main.child(button(
                cx,
                "audit-type",
                if self.connections {
                    "查看操作审计"
                } else {
                    "查看连接日志"
                },
                false,
                |this, w, cx| {
                    set(&this.search, "", w, cx);
                    this.desk.query.clear();
                    this.connections = !this.connections;
                    this.rows.clear();
                    this.waiting = false;
                    this.view += 1;
                    this.query(cx);
                },
            ));
        }
        if self.tab == 8 {
            let mut bar = h_flex().gap_2();
            for (i, label) in ["在线", "日活", "金币"].into_iter().enumerate() {
                bar = bar.child(button(
                    cx,
                    ("trend", i),
                    label,
                    self.metric.is_empty() && self.trend == i,
                    move |this, _, _| {
                        this.trend = i;
                        this.metric.clear();
                    },
                ));
            }
            for (i, (label, n)) in [
                ("1 小时", 60),
                ("6 小时", 360),
                ("24 小时", 1440),
                ("7 天", 10080),
                ("30 天", 43200),
            ]
            .into_iter()
            .enumerate()
            {
                bar = bar.child(button(
                    cx,
                    ("period", i),
                    label,
                    n == self.minutes,
                    move |this, _, cx| {
                        this.minutes = n;
                        this.offset = 0;
                        this.request_history(cx);
                    },
                ));
            }
            bar = bar
                .flex_wrap()
                .child(button(
                    cx,
                    "prev-period",
                    "上一时段",
                    false,
                    |this, _, cx| {
                        this.offset = (this.offset + this.minutes).min(43200 - this.minutes);
                        this.request_history(cx);
                    },
                ))
                .child(button(
                    cx,
                    "next-period",
                    "下一时段",
                    false,
                    |this, _, cx| {
                        this.offset = this.offset.saturating_sub(this.minutes);
                        this.request_history(cx)
                    },
                ))
                .child(button(
                    cx,
                    "now-period",
                    "最近",
                    self.offset == 0,
                    |this, _, cx| {
                        this.offset = 0;
                        this.request_history(cx);
                    },
                ))
                .child(button(
                    cx,
                    "history-csv",
                    "导出趋势",
                    false,
                    |this, _, _| {
                        let mut rows = this.history.clone();
                        for row in &mut rows {
                            if let Some(obj) = row.as_object_mut()
                                && let Some(v) = obj.remove("指标")
                                && !this.metric.is_empty()
                            {
                                obj.insert(format!("{} P95", this.metric), v);
                            }
                        }
                        this.export(&rows, "历史趋势")
                    },
                ));
            main = main.child(bar);
        }
        if self.tab == 8 && !self.history.is_empty() {
            let series = if self.metric.is_empty() {
                ["在线", "日活", "金币"][self.trend]
            } else {
                "指标"
            };
            let name = if self.metric.is_empty() {
                series.to_owned()
            } else {
                format!("{} P95", self.metric)
            };
            let begin = text(&self.history.last().unwrap()["时间"]);
            let end = text(&self.history[0]["时间"]);
            let max = self
                .history
                .iter()
                .filter_map(|v| v[series].as_u64())
                .max()
                .unwrap_or(0);
            let mut chart = h_flex().h(px(110.)).items_end().gap_1();
            for row in self.history.iter().rev() {
                let h = row[series].as_u64().unwrap_or_default() as f32 / max.max(1) as f32;
                chart = chart.child(
                    div()
                        .flex_1()
                        .rounded_sm()
                        .bg(rgb(0x218e7d))
                        .h(px(2. + h * 104.)),
                )
            }
            main = main
                .child(format!(
                    "{name}峰值 {max}    {begin} 至 {end} 北京时间    ·    点选下方指标查看历史"
                ))
                .child(chart)
        }
        main
    }
}
