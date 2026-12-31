use super::*;
use presentation::label;
use workbench::{accent, link, panel};
impl Console {
    pub(super) fn servers(&self, cx: &mut Context<Self>) -> Div {
        let mut out = v_flex().gap_3().child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(button(
                    cx,
                    "new",
                    "＋ 新建连接",
                    true,
                    |this, w, cx| {
                        this.load(
                            &Profile {
                                port: "22".into(),
                                admin: "12345".into(),
                                ..Default::default()
                            },
                            w,
                            cx,
                        );
                        this.desk.editing = None;
                        this.show_detail("管理连接", Value::Null)
                    },
                ))
                .child(button(
                    cx,
                    "auto",
                    "启动时自动连接最近服务器",
                    self.book.auto,
                    |this, _, _| {
                        this.book.auto = !this.book.auto;
                        if let Err(e) = this.book.save() {
                            this.notice = e.to_string()
                        }
                    },
                ))
                .child(link(cx, "release", "GitHub Releases ↗", |_, _, cx| {
                    cx.open_url(RELEASES)
                })),
        );
        for (i, p) in self.book.profiles.iter().enumerate() {
            let profile = p.clone();
            let other = p.clone();
            let name = p.name.clone();
            let active = self.worker.is_some() && i == 0;
            let addr = if p.host.is_empty() {
                format!("本机　127.0.0.1:{}", p.admin)
            } else {
                format!(
                    "SSH　{}@{}:{}　→　127.0.0.1:{}",
                    p.user, p.host, p.port, p.admin
                )
            };
            let mut card = h_flex()
                .gap_2()
                .flex_wrap()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(p.name.clone()),
                        )
                        .child(
                            div()
                                .text_sm()
                                .truncate()
                                .text_color(cx.theme().muted_foreground)
                                .child(addr),
                        ),
                )
                .child(link(cx, ("edit", i), "编辑", move |this, w, cx| {
                    this.load(&profile, w, cx);
                    this.show_detail("管理连接", Value::Null)
                }));
            if active {
                if let Some(fp) = self.fingerprint.clone() {
                    card = card.child(button(
                        cx,
                        "check",
                        "核对指纹",
                        true,
                        move |this, _, _| this.show_detail("核对主机指纹", json!(fp)),
                    ))
                }
                card = card.child(button(cx, "disconnect", "断开", false, |this, w, cx| {
                    this.disconnect(w, cx)
                }))
            } else {
                card = card
                    .child(link(cx, ("delete", i), "移除", move |this, _, _| {
                        this.show_detail("移除连接", json!(name))
                    }))
                    .child(button(
                        cx,
                        ("connect", i),
                        "连接",
                        true,
                        move |this, w, cx| {
                            this.load(&other, w, cx);
                            this.connect(w, cx)
                        },
                    ))
            }
            out = out.child(panel(cx).p_4().child(card))
        }
        out
    }
    pub(super) fn cards(&self, cx: &mut Context<Self>) -> Div {
        let mut line = h_flex().gap_3().flex_none();
        let flows = presentation::flows(&self.rows).map(|v| json!(v.to_string()));
        for i in 0..4 {
            let (title, val, dest) = match self.tab {
                6 => (
                    ["流入", "流出", "净变动", "流水笔数"][i],
                    &flows[i],
                    if i == 3 { 9 } else { 6 },
                ),
                1 if i == 3 => ("运营任务", &self.desk.tasks, 7),
                8 => {
                    let r = self.rows.get(i);
                    (
                        r.and_then(|v| v["name"].as_str()).unwrap_or("未采样"),
                        r.map(|v| &v["p95"]).unwrap_or(&Value::Null),
                        8,
                    )
                }
                _ => (
                    ["玩家账号", "角色总数", "在线玩家", "停用账号"][i],
                    &self.counts[i],
                    [2, 3, 4, 2][i],
                ),
            };
            let metric = title.to_owned();
            let tile = panel(cx)
                .flex_1()
                .min_w_0()
                .p_4()
                .gap_2()
                .child(
                    div()
                        .truncate()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(if self.tab == 8 {
                            format!("{title} · P95")
                        } else {
                            title.into()
                        }),
                )
                .child(
                    div()
                        .text_2xl()
                        .truncate()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if i == 2 {
                            accent(cx)
                        } else {
                            cx.theme().foreground
                        })
                        .child(text(val)),
                );
            line = line.child(
                tile.id(("tile", i))
                    .cursor_pointer()
                    .hover(|s| s.border_color(accent(cx)))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        if dest == 8 {
                            this.metric = metric.clone();
                            this.offset = 0;
                            this.request_history(cx)
                        } else {
                            this.jump(
                                dest,
                                if dest == 6 && i < 2 {
                                    ["流入", "流出"][i]
                                } else {
                                    ""
                                },
                                w,
                                cx,
                            );
                            if dest == 2 && i == 3 {
                                this.filter = 2;
                                this.reload(cx)
                            }
                        }
                        cx.notify()
                    })),
            )
        }
        line
    }
    pub(super) fn overview(&self, cx: &mut Context<Self>) -> Div {
        let rows = &self.desk.history;
        let peak = rows
            .iter()
            .filter_map(|r| r["在线"].as_u64())
            .max()
            .unwrap_or(0);
        let mut bars = h_flex().items_end().h(px(100.)).gap_1();
        for (i, r) in rows.iter().rev().enumerate() {
            let sample = r.clone();
            let val = r["在线"].as_u64().unwrap_or(0);
            bars = bars.child(
                div()
                    .flex_1()
                    .h(px(2. + 94. * val as f32 / peak.max(1) as f32))
                    .bg(accent(cx))
                    .rounded_sm()
                    .id(("sample", i))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.show_detail("历史采样", sample.clone());
                        cx.notify()
                    })),
            )
        }
        let mut events = panel(cx).flex_1().min_w_0().gap_1().p_4().child(
            h_flex().justify_between().child("近期操作").child(link(
                cx,
                "audit",
                "全部 ›",
                |this, w, cx| this.jump(9, "", w, cx),
            )),
        );
        if self.desk.recent.is_empty() {
            events = events.child("暂无操作记录")
        }
        for (i, row) in self.desk.recent.iter().take(3).enumerate() {
            let key = row_id(row);
            events = events.child(
                link(
                    cx,
                    ("audit", i),
                    format!(
                        "{}　{}　{}",
                        display("指令", &row["指令"]),
                        text(&row["目标"]),
                        display("时间", &row["时间"])
                    ),
                    move |this, w, cx| this.jump(9, &key, w, cx),
                )
                .truncate(),
            )
        }
        v_flex()
            .gap_4()
            .child(
                h_flex()
                    .items_start()
                    .gap_3()
                    .child(
                        panel(cx)
                            .flex_1()
                            .min_w_0()
                            .p_4()
                            .gap_2()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .child(if rows.is_empty() {
                                        "等待首个历史采样".into()
                                    } else {
                                        format!("近 1 小时在线峰值　{peak}")
                                    })
                                    .child(link(
                                        cx,
                                        "monitor",
                                        "性能监控 ›",
                                        |this, w, cx| this.visit(8, w, cx),
                                    )),
                            )
                            .child(bars),
                    )
                    .child(events),
            )
            .child("玩家账号 · 最近注册优先")
    }
    pub(super) fn settings(&self, cx: &mut Context<Self>) -> Div {
        let mut out = v_flex().gap_3();
        for (i, key) in ["login", "registration", "school", "xp", "gold", "drop"]
            .into_iter()
            .enumerate()
        {
            let val = self
                .rows
                .iter()
                .find(|r| r["设置"] == key)
                .map(|r| r["当前值"].clone());
            let current = val
                .as_ref()
                .map(|v| {
                    if key == "school" {
                        presentation::SCHOOLS
                            .into_iter()
                            .map(|k| {
                                format!(
                                    "{} {}",
                                    label(k),
                                    if v[k] == false { "关闭" } else { "开放" }
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("　")
                    } else {
                        display("当前值", v)
                    }
                })
                .unwrap_or_else(|| "未设置".into());
            let data = json!({"设置":key,"当前值":val.unwrap_or_else(||match key{"school"=>json!({}),"login"|"registration"=>json!(true),_=>json!(1)})});
            out = out.child(
                panel(cx).p_3().child(
                    h_flex()
                        .gap_3()
                        .child(div().w(px(116.)).child(label(key)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_color(accent(cx))
                                .child(current),
                        )
                        .child(button(
                            cx,
                            ("set", i),
                            "修改",
                            false,
                            move |this, w, cx| {
                                this.launch("设置参数", "setting", data.clone(), w, cx)
                            },
                        )),
                ),
            )
        }
        let mut bar = h_flex().flex_wrap().gap_2();
        for (i, &(name, op)) in actions(12).iter().enumerate().skip(1) {
            bar = bar.child(button(
                cx,
                ("service", i),
                name,
                false,
                move |this, w, cx| this.launch(name, op, Value::Null, w, cx),
            ))
        }
        let mut service = panel(cx)
            .p_4()
            .gap_3()
            .child("服务状态　·　开放服务可取消倒计时");
        for row in &self.rows {
            if matches!(row["设置"].as_str(), Some("maintenance" | "stop")) {
                service = service.child(format!(
                    "{}　{}",
                    display("设置", &row["设置"]),
                    if row["设置"] == "stop" {
                        display("action", &row["当前值"]["action"])
                    } else {
                        display("当前值", &row["当前值"])
                    }
                ))
            }
        }
        if let Some(t) = self.desk.stop {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            service = service.child(format!("剩余 {} 秒", t.saturating_sub(now)))
        }
        out.child(service.child(bar))
    }
}
