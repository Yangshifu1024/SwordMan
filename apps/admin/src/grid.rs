use super::*;
use presentation::{columns, offers};
use workbench::{accent, link, panel};
impl Console {
    pub(super) fn launch(
        &mut self,
        label: &'static str,
        op: &'static str,
        row: Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_dialog();
        self.selected = row;
        self.begin(label, op, w, cx)
    }
    pub(super) fn run_search(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.desk.query = value(&self.search, cx).trim().to_owned();
        self.page = 0;
        self.desk.facets[self.tab] = None;
        self.reload(cx)
    }
    fn turn(&mut self, page: u32, cx: &App) {
        self.page = page;
        self.selected = Value::Null;
        if self.tab <= 4 {
            self.rows.clear();
            self.reload(cx)
        }
    }
    fn inspect(&mut self, row: Value, w: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.tab, 3 | 4) {
            self.launch("角色详情", "detail", row, w, cx);
            return;
        }
        if self.tab == 8 {
            self.metric = text(&row["name"]);
            self.offset = 0;
            self.request_history(cx);
            self.desk.scroll[8].set_offset(point(px(0.), px(0.)));
            return;
        }
        self.selected = row.clone();
        self.show_detail("记录详情", row)
    }
    fn filters(&self, cx: &mut Context<Self>) -> Div {
        let mut tools = h_flex()
            .gap_2()
            .flex_wrap()
            .child(div().w(px(195.)).child(Input::new(&self.search)))
            .child(button(cx, "apply", "查询", true, Self::run_search));
        if matches!(self.tab, 2 | 3) {
            let labels = if self.tab == 2 {
                ["全部", "启用", "停用"]
            } else {
                ["全部", "在线", "离线"]
            };
            for (i, label) in labels.into_iter().enumerate() {
                tools = tools.child(button(
                    cx,
                    ("filter", i),
                    label,
                    self.filter == i as u8,
                    move |this, _, cx| {
                        this.filter = i as u8;
                        this.desk.facets[this.tab] = None;
                        this.turn(0, cx)
                    },
                ))
            }
        }
        let tab = self.tab;
        tools
            .child(button(
                cx,
                "facet",
                self.desk.facets[tab]
                    .as_ref()
                    .map(|(_, v)| v.clone())
                    .unwrap_or_else(|| "筛选".into()),
                self.desk.facets[tab].is_some(),
                |this, _, _| this.show_detail("筛选记录", Value::Null),
            ))
            .child(link(cx, "reset", "重置", move |this, w, cx| {
                this.sort.clear();
                this.scene.clear();
                this.jump(tab, "", w, cx)
            }))
            .child(div().flex_1())
            .child(link(cx, "shrink", "列宽 −", |this, _, _| {
                this.width = (this.width - 20.).max(78.)
            }))
            .child(link(cx, "grow", "＋", |this, _, _| {
                this.width = (this.width + 20.).min(350.)
            }))
            .child(button(cx, "export", "导出 CSV", false, |this, _, cx| {
                this.export(&this.sorted(cx), PAGES[this.tab])
            }))
    }
    pub(super) fn facets(&self, cx: &mut Context<Self>) -> Div {
        let mut out = v_flex().gap_3().child(button(
            cx,
            "clear-facet",
            "全部记录",
            false,
            |this, _, _| {
                this.desk.facets[this.tab] = None;
                this.close_dialog()
            },
        ));
        for (i, &key) in columns(self.tab, self.connections).iter().enumerate() {
            let values = self
                .rows
                .iter()
                .filter(|r| !r[key].is_null())
                .map(|r| display(key, &r[key]))
                .collect::<std::collections::BTreeSet<_>>();
            if values.len() > 25
                || values.is_empty()
                || values.iter().any(|v| v.chars().count() > 24)
            {
                continue;
            }
            let mut line = h_flex()
                .gap_2()
                .flex_wrap()
                .child(div().w(px(90.)).child(caption(key).to_string()));
            for (j, v) in values.into_iter().enumerate() {
                line = line.child(button(
                    cx,
                    ("option", i * 30 + j),
                    v.clone(),
                    false,
                    move |this, _, _| {
                        this.desk.facets[this.tab] = Some((key.into(), v.clone()));
                        if this.tab > 4 {
                            this.page = 0
                        }
                        this.close_dialog()
                    },
                ))
            }
            out = out.child(line)
        }
        out
    }
    pub(super) fn grid(&self, cx: &mut Context<Self>) -> Div {
        let rows = self.sorted(cx);
        let remote = self.tab <= 4;
        let count = if remote {
            self.total as usize
        } else {
            rows.len()
        };
        let size = if remote {
            10
        } else {
            self.desk.sizes[self.tab]
        };
        let pages = count.div_ceil(size).max(1);
        let page = (self.page as usize).min(pages - 1);
        let cols = columns(self.tab, self.connections);
        let width = |k: &str| {
            self.width
                * match k {
                    "event" => 4.0,
                    "时间" | "开始" | "断开" | "login" | "at" | "截止" | "删除时间" => {
                        1.7
                    }
                    "id" | "ID" | "level" | "online" | "roles" => 0.72,
                    _ => 1.,
                }
        };
        let theme = cx.theme().clone();
        let line = |header: bool, selected: bool| {
            h_flex()
                .flex_none()
                .h(px(if header { 38. } else { 46. }))
                .border_b_1()
                .border_color(theme.border)
                .text_sm()
                .bg(if header {
                    theme.secondary
                } else if selected {
                    theme.accent
                } else {
                    theme.background
                })
        };
        let mut head = line(true, false);
        for (i, &k) in cols.iter().enumerate() {
            let mark = if self.sort == k {
                if self.desc { " ↓" } else { " ↑" }
            } else {
                ""
            };
            head = head.child(
                button(
                    cx,
                    ("sort", i),
                    format!("{}{mark}", caption(k)),
                    false,
                    move |this, _, _| {
                        this.desc = this.sort == k && !this.desc;
                        this.sort = k.into()
                    },
                )
                .flex_none()
                .w(px(width(k)))
                .truncate(),
            )
        }
        let mut list = v_flex()
            .flex_none()
            .min_w(px(cols.iter().map(|k| width(k)).sum()))
            .child(head);
        let mut fixed = v_flex()
            .flex_none()
            .w(px(211.))
            .border_l_1()
            .border_color(cx.theme().border)
            .child(line(true, false).px_3().child("操作"));
        for (i, row) in rows
            .iter()
            .skip(if remote { 0 } else { page * size })
            .take(size)
            .enumerate()
        {
            let selected = self.selected == *row;
            let a = row.clone();
            let b = a.clone();
            let c = a.clone();
            let d = a.clone();
            let mut entry = line(false, selected)
                .id(("row", i))
                .cursor_pointer()
                .hover(|s| s.bg(cx.theme().accent))
                .on_click(cx.listener(move |this, e: &ClickEvent, w, cx| {
                    this.desk.requested = None;
                    this.selected = a.clone();
                    if e.click_count() == 2 {
                        this.inspect(a.clone(), w, cx)
                    }
                    cx.notify()
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _, _, cx| {
                        this.selected = b.clone();
                        this.show_detail("更多操作", b.clone());
                        cx.notify()
                    }),
                );
            for (j, &k) in cols.iter().enumerate() {
                let mut cell = div().flex_none().w(px(width(k))).px_3().truncate().child(
                    if row[k].is_null() && k != "截止" {
                        "—".into()
                    } else {
                        display(k, &row[k])
                    },
                );
                if j == 0 {
                    cell = cell.font_weight(FontWeight::SEMIBOLD)
                }
                if row[k] == true || row[k] == "done" {
                    cell = cell.text_color(accent(cx))
                }
                entry = entry.child(cell)
            }
            list = list.child(entry);
            let mut controls = line(false, selected).px_1().child(link(
                cx,
                ("inspect", i),
                if self.tab == 8 { "趋势" } else { "详情" },
                move |this, w, cx| this.inspect(c.clone(), w, cx),
            ));
            let opts = offers(self.tab, row);
            if let Some(&(name, op)) = opts
                .iter()
                .find(|(_, op)| *op == "level")
                .or_else(|| opts.first())
            {
                let r = row.clone();
                controls = controls.child(link(cx, ("quick", i), name, move |this, w, cx| {
                    this.launch(name, op, r.clone(), w, cx)
                }))
            }
            if opts.len() > 1 || self.tab == 8 {
                controls = controls.child(link(cx, ("more", i), "更多", move |this, _, _| {
                    this.selected = d.clone();
                    this.show_detail("更多操作", d.clone())
                }))
            }
            fixed = fixed.child(controls)
        }
        let mut foot = h_flex()
            .p_3()
            .gap_2()
            .text_sm()
            .flex_wrap()
            .child(format!("共 {count} 条　{}/{} 页", page + 1, pages))
            .child(div().flex_1());
        if remote {
            foot = foot.child("每页 10 条 · 筛选、排序与导出仅限当前页")
        } else {
            for n in [5, 10, 20] {
                foot = foot.child(
                    link(cx, ("size", n), format!("{n} 条"), move |this, _, _| {
                        this.desk.sizes[this.tab] = n;
                        this.page = 0
                    })
                    .when(size == n, |s| s.bg(cx.theme().secondary)),
                )
            }
        }
        if page > 0 {
            foot = foot.child(button(
                cx,
                "prev",
                "上一页",
                false,
                move |this, _, cx| this.turn(page as u32 - 1, cx),
            ))
        }
        if page + 1 < pages {
            foot = foot.child(button(
                cx,
                "next",
                "下一页",
                false,
                move |this, _, cx| this.turn(page as u32 + 1, cx),
            ))
        }
        panel(cx)
            .overflow_hidden()
            .child(self.filters(cx).p_3())
            .child(
                h_flex()
                    .items_start()
                    .flex_none()
                    .child(
                        div()
                            .id(("columns", self.tab))
                            .flex_1()
                            .min_w_0()
                            .overflow_x_scroll()
                            .child(list),
                    )
                    .child(fixed),
            )
            .when(rows.is_empty(), |p| {
                p.child(div().p_5().child(if self.waiting {
                    "正在读取…"
                } else {
                    "暂无匹配记录"
                }))
            })
            .child(foot)
    }
}
