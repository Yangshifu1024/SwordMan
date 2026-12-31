use super::*;
use gpui_component::scroll::{Scrollbar, ScrollbarShow};

impl Console {
    pub(super) fn dialog_open(&self) -> bool {
        self.action.is_some() || self.detail.is_some()
    }

    pub(super) fn show_detail(&mut self, title: &'static str, data: Value) {
        self.dialog_scroll = ScrollHandle::new();
        self.desk.requested = None;
        self.desk.raw = false;
        self.detail = Some((title, data));
    }

    pub(super) fn close_dialog(&mut self) {
        // 关闭后到达的预览不能覆盖下一次操作。
        self.view += 1;
        self.waiting = false;
        self.preview = Value::Null;
        self.params.clear();
        self.action = None;
        self.detail = None;
    }

    fn fields(&self, op: &'static str, cx: &mut Context<Self>) -> Div {
        let mut f = v_flex().flex_none().w_full().gap_3();
        if !matches!(
            op,
            "mail"
                | "reward"
                | "notice"
                | "activity"
                | "daily"
                | "create"
                | "undo"
                | "setting"
                | "open"
                | "restart"
                | "shutdown"
                | "maintenance"
        ) {
            f = f.child(format!(
                "目标　{}　#{}",
                row_name(&self.selected),
                value(&self.target, cx)
            ))
        }
        for (index, (k, input)) in labels(op).iter().zip(&self.params).enumerate() {
            if op == "notice" && (3..=6).contains(&index) {
                continue;
            }
            if index == 0 && matches!(op, "password" | "undo" | "setting") {
                let v = value(input, cx);
                f = f.child(if op == "setting" {
                    presentation::label(&v).to_owned()
                } else {
                    v
                });
                continue;
            }
            if presentation::delivery(op) && index == 2 {
                let mut tabs = h_flex().gap_2().flex_wrap();
                for (i, name) in ["角色名单", "指定账号", "条件筛选", "全服角色"]
                    .into_iter()
                    .enumerate()
                {
                    tabs = tabs.child(button(
                        cx,
                        ("audience", i),
                        name,
                        self.desk.audience == i,
                        move |this, w, cx| {
                            if this.desk.audience != i {
                                set(&this.params[2], "", w, cx);
                                this.desk.audience = i
                            }
                        },
                    ))
                }
                f = f.child("投递范围").child(tabs);
                match self.desk.audience {
                    2 => {
                        f = f
                            .child("按北京时间筛选，起始日包含当天，截止日不含当天")
                            .child(choices(
                                &self.desk.conditions[0],
                                &presentation::SCHOOLS,
                                cx,
                            ));
                        for field in &self.desk.conditions {
                            f = f.child(Input::new(field))
                        }
                    }
                    3 => f = f.child("即将面向全服角色，请在预览中核对总人数和资产。"),
                    n => {
                        f = f
                            .child(if n == 0 {
                                "角色 ID，以逗号或空格分隔"
                            } else {
                                "账号 ID"
                            })
                            .child(Input::new(input))
                    }
                }
                continue;
            }
            if op == "punish" && index == 0 {
                f = f.child(choices(
                    input,
                    &[
                        "ban",
                        "mute",
                        "mute_world",
                        "mute_team",
                        "mute_near",
                        "mute_private",
                        "mute_guild",
                        "trade",
                        "host",
                    ],
                    cx,
                ))
            }
            if op == "activity" && index == 8 {
                f = f.child(choices(input, &["field", "trial", "boss"], cx))
            }
            if op == "setting" {
                match value(&self.params[0], cx).as_str() {
                    "login" | "registration" => {
                        f = f.child(choices(input, &["true", "false"], cx));
                        continue;
                    }
                    "school" => {
                        let settings = serde_json::from_str::<Value>(&value(input, cx))
                            .unwrap_or_else(|_| json!({}));
                        for (i, key) in presentation::SCHOOLS.into_iter().enumerate() {
                            let active = settings[key] != false;
                            f = f.child(button(
                                cx,
                                ("school", i),
                                format!(
                                    "{}　{}",
                                    presentation::label(key),
                                    if active { "开放" } else { "关闭" }
                                ),
                                active,
                                move |this, w, cx| {
                                    if let Ok(mut map) =
                                        serde_json::from_str::<Value>(&value(&this.params[1], cx))
                                    {
                                        map[key] = json!(!active);
                                        set(&this.params[1], &map.to_string(), w, cx)
                                    }
                                },
                            ))
                        }
                        continue;
                    }
                    _ => {}
                }
            }

            f = f.child(
                v_flex()
                    .gap_1()
                    .child(div().text_sm().child(*k))
                    .child(Input::new(input)),
            )
        }
        if presentation::delivery(op) && self.desk.audience == 0 {
            f = f.child(button(
                cx,
                "import-actors",
                "导入名单 · 单列角色 ID",
                false,
                |this, w, cx| {
                    let paths = cx.prompt_for_paths(PathPromptOptions {
                        files: true,
                        directories: false,
                        multiple: false,
                        prompt: None,
                    });
                    let input = this.params[2].clone();
                    let weak = cx.weak_entity();
                    w.spawn(cx, async move |cx| {
                        let Ok(Ok(Some(paths))) = paths.await else {
                            return;
                        };
                        let Some(path) = paths.first() else {
                            return;
                        };
                        let result = forms::import_list(path);
                        let _ = cx.update(|window, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                if this.params.get(2) != Some(&input) {
                                    return;
                                }
                                match result {
                                    Ok(ids) => {
                                        set(
                                            &input,
                                            &ids.iter()
                                                .map(i64::to_string)
                                                .collect::<Vec<_>>()
                                                .join(","),
                                            window,
                                            cx,
                                        );
                                        this.notice = format!(
                                            "已导入 {} 个不同角色 ID，实际人数以预览为准",
                                            ids.len()
                                        );
                                    }
                                    Err(error) => {
                                        set(&input, "", window, cx);
                                        this.notice = error;
                                    }
                                }
                                cx.notify();
                            });
                        });
                    })
                    .detach();
                },
            ));
        }
        if op == "punish" {
            f=f.child("频道 world 世界、team 队伍、near 附近、guild 公会、private 私信。全频道禁言使用 mute");
        }
        if matches!(op, "item" | "mail" | "reward" | "daily")
            && let Some(items) = self.items.as_object()
        {
            let mut options = h_flex().flex_wrap().gap_1();
            let n = if op == "item" { 0 } else { 5 };
            for (i, (name, code)) in items.iter().enumerate() {
                let code = text(code);
                options = options.child(button(
                    cx,
                    ("item", i),
                    name.clone(),
                    false,
                    move |this, w, cx| set(&this.params[n], &code, w, cx),
                ));
            }
            f = f.child("点选物品填入代码").child(options);
        }

        f.child(
            v_flex()
                .gap_1()
                .child("操作原因")
                .child(Input::new(&self.reason)),
        )
    }
    fn preview_request(&mut self, op: &str, cx: &App) {
        let mut fields = self.params.iter().map(|v| value(v, cx)).collect::<Vec<_>>();
        if value(&self.reason, cx).trim().is_empty() {
            self.notice = "请填写操作原因".into();
            return;
        }
        if presentation::delivery(op) {
            let conditions = self
                .desk
                .conditions
                .iter()
                .map(|v| value(v, cx))
                .collect::<Vec<_>>();
            match presentation::audience(self.desk.audience, &fields[2], &conditions) {
                Ok(v) => fields[2] = v,
                Err(e) => {
                    self.notice = e;
                    return;
                }
            }
        }
        match forms::request(
            op,
            &value(&self.target, cx),
            &fields,
            &value(&self.reason, cx),
        ) {
            Ok(req) => {
                self.view += 1;
                self.notice = "正在生成预览…".into();
                self.send(req)
            }
            Err(e) => self.notice = e,
        }
    }

    fn back_to_edit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.view += 1;
        self.preview = Value::Null;
        self.dialog_scroll = ScrollHandle::new();
        self.notice.clear();
        set(&self.verify, "", w, cx);
    }

    fn confirm(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.preview.is_null() {
            return;
        }
        let server = value(&self.verify, cx);
        if self.preview["risk"] == 3 && self.preview["server"] != server {
            self.notice = "请核对并输入完整的服务器名称".into();
            self.dialog_scroll.scroll_to_bottom();
            return;
        }
        let key = text(&self.preview["key"]);
        self.desk.committing = true;
        self.notice = format!("正在核对结果  {key}");
        self.send(json!({"op":"confirm","key":key,"server":server}));
        self.close_dialog();
    }

    pub(super) fn dialog(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        if !self.dialog_open() {
            return None;
        }
        if !self.dialog_focus.contains_focused(window, cx) {
            window.focus(&self.dialog_focus);
        }
        let mut footer = h_flex()
            .flex_none()
            .gap_2()
            .px_5()
            .py_3()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(div().flex_1().min_w_0().truncate().text_sm().child(
                if self.action.is_some()
                    || self.detail.as_ref().is_some_and(|(t, _)| *t == "管理连接")
                {
                    self.notice.clone()
                } else {
                    String::new()
                },
            ))
            .child(button(
                cx,
                "dismiss",
                if self.action.is_some() {
                    "取消"
                } else {
                    "关闭"
                },
                false,
                |this, _, _| this.close_dialog(),
            ));
        let mut body = v_flex().w_full().flex_none().p_5().gap_3();
        let heading = if let Some((label, op)) = self.action {
            if self.preview.is_null() {
                body = body.child(self.fields(op, cx));
                footer = footer.child(button(
                    cx,
                    "preview",
                    "预览影响",
                    true,
                    move |this, _, cx| this.preview_request(op, cx),
                ));
                label.to_owned()
            } else {
                body = body
                    .child(self.readout(&self.preview["summary"], cx))
                    .child(format!("操作原因　{}", value(&self.reason, cx)));
                if self.preview["risk"] == 3 {
                    body = body
                        .child(format!(
                            "请输入「{}」以确认操作",
                            text(&self.preview["server"])
                        ))
                        .child(Input::new(&self.verify));
                }
                footer = footer
                    .child(button(cx, "edit", "返回修改", false, Self::back_to_edit))
                    .child(button(cx, "confirm", "确认执行", true, Self::confirm));
                format!("{label} · 预览影响  L{}", self.preview["risk"])
            }
        } else {
            let (title, data) = self.detail.as_ref()?;
            body = body.child(match *title {
                "全局搜索" => self.search_body(cx),
                "筛选记录" => self.facets(cx),
                "管理连接" => {
                    if self.worker.is_none()
                        || self.book.profiles.first().map(|p| &p.name) != self.desk.editing.as_ref()
                    {
                        footer = footer.child(button(
                            cx,
                            "save-only",
                            "仅保存",
                            false,
                            |this, w, cx| this.save_profile(false, w, cx),
                        ))
                    }
                    footer = footer.child(button(
                        cx,
                        "connect",
                        "保存并连接",
                        true,
                        |this, w, cx| this.connect(w, cx),
                    ));
                    self.connect_view(cx)
                }
                "核对主机指纹" => {
                    footer = footer.child(button(
                        cx,
                        "trust",
                        "已核实并信任",
                        true,
                        |this, _, _| {
                            this.close_dialog();
                            this.fingerprint = None;
                            this.send(json!({"op":"trust"}))
                        },
                    ));
                    v_flex()
                        .gap_3()
                        .child("请通过可信渠道核对 SSH 指纹。")
                        .child(text(data))
                }
                "移除连接" => {
                    let name = text(data);
                    footer = footer.child(button(
                        cx,
                        "remove",
                        "确认移除",
                        true,
                        move |this, _, _| {
                            this.book.profiles.retain(|p| p.name != name);
                            if let Err(e) = this.book.save() {
                                this.notice = e.to_string()
                            }
                            this.close_dialog()
                        },
                    ));
                    v_flex().child(format!("移除本地配置「{}」？密钥文件将保留。", text(data)))
                }
                _ => self.details(title, data, cx),
            });
            title.to_string()
        };
        let header = h_flex()
            .flex_none()
            .px_5()
            .py_3()
            .gap_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(heading),
            )
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.server.clone()),
            )
            .child(button(cx, "close-dialog", "×", false, |this, _, _| {
                this.close_dialog()
            }));
        // 短表单收紧留白，物品目录和长预览仍使用完整高度。
        let max_height = match self.action {
            Some((_, op)) if self.preview.is_null() && op != "item" => {
                (360. + 76. * self.params.len() as f32).min(680.)
            }
            None if self
                .detail
                .as_ref()
                .is_some_and(|(_, data)| data.as_object().is_some_and(|m| m.len() <= 3)) =>
            {
                420.
            }
            _ => 680.,
        };
        let content = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("dialog-content")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.dialog_scroll)
                    .child(body),
            )
            .child(div().absolute().inset_0().child(
                Scrollbar::vertical(&self.dialog_scroll).scrollbar_show(ScrollbarShow::Always),
            ));
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .bg(rgba(0x081b2266))
                .flex()
                .items_center()
                .justify_center()
                .p_4()
                .track_focus(&self.dialog_focus)
                .tab_group()
                .capture_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    if event.keystroke.key == "escape" {
                        this.close_dialog();
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .child(
                    v_flex()
                        .size_full()
                        .max_w(px(720.))
                        .max_h(px(max_height))
                        .rounded_xl()
                        .shadow_lg()
                        .bg(cx.theme().background)
                        .child(header)
                        .child(content)
                        .child(footer),
                ),
        )
    }
}

impl Console {
    fn details(&self, title: &str, data: &Value, cx: &mut Context<Self>) -> Div {
        let mut out = v_flex().gap_3().flex_none();
        if matches!(title, "记录详情" | "地图标记" | "更多操作" | "角色详情") {
            let row = if title == "角色详情" {
                &self.selected
            } else {
                data
            };
            let mut tools = h_flex().flex_wrap().gap_2();
            if self.tab == 2 || matches!(self.tab, 3 | 4) {
                let q = text(&row["username"]);
                let (dest, name) = if self.tab == 2 {
                    (3, "关联角色")
                } else {
                    (2, "查看账号")
                };
                tools = tools.child(button(cx, "related", name, false, move |this, w, cx| {
                    this.jump(dest, &q, w, cx)
                }))
            }
            if self.tab == 6
                && let Some(id) = row["角色"].as_i64()
            {
                tools = tools.child(button(
                    cx,
                    "actor",
                    "查看角色",
                    false,
                    move |this, w, cx| this.launch("角色详情", "detail", json!({"id":id}), w, cx),
                ))
            }
            if self.tab == 9 && !self.connections {
                let key = row_id(row);
                tools = tools.child(button(
                    cx,
                    "outcome",
                    "查看执行结果",
                    false,
                    move |this, _, _| {
                        this.close_dialog();
                        this.send(json!({"op":"result","key":key}))
                    },
                ))
            }
            for (i, (name, op)) in presentation::offers(self.tab, row).into_iter().enumerate() {
                if title == "角色详情" && op == "detail" {
                    continue;
                }
                let r = row.clone();
                tools = tools.child(button(cx, ("do", i), name, false, move |this, w, cx| {
                    this.launch(name, op, r.clone(), w, cx)
                }))
            }
            out = out
                .child(format!("{}　{}", row_name(row), row_id(row)))
                .child(tools);
            if title == "角色详情" {
                out = out.child(summary(row, cx))
            }
        }
        if title == "操作结果" {
            let key = text(&data["key"]);
            out = out.child(button(
                cx,
                "trace",
                "查看操作审计",
                false,
                move |this, w, cx| {
                    this.connections = false;
                    this.jump(9, &key, w, cx)
                },
            ))
        }
        out.child(self.readout(data, cx))
    }
    fn readout(&self, data: &Value, cx: &mut Context<Self>) -> Div {
        let mut out = v_flex().gap_3();
        if data["原值"].is_array() && data["新值"].is_array() {
            for (i, k) in ["名号", "等级", "金币"].iter().enumerate() {
                let from = &data["原值"][i];
                let to = &data["新值"][i];
                out = out.child(
                    h_flex()
                        .gap_3()
                        .child(div().w(px(96.)).child(*k))
                        .child(text(from))
                        .child("→")
                        .child(div().text_color(workbench::accent(cx)).child(text(to))),
                )
            }
        }
        out = out.child(summary(data, cx)).child(button(
            cx,
            "raw",
            if self.desk.raw {
                "收起原始数据"
            } else {
                "查看原始数据"
            },
            false,
            |this, _, _| this.desk.raw = !this.desk.raw,
        ));
        if self.desk.raw {
            for chunk in serde_json::to_string_pretty(data)
                .unwrap_or_default()
                .lines()
                .collect::<Vec<_>>()
                .chunks(40)
            {
                out = out.child(div().text_sm().child(chunk.join("\n")))
            }
        }
        out
    }
}
fn summary(data: &Value, cx: &App) -> Div {
    let mut out = v_flex().gap_1().text_sm().flex_none().w_full();
    let Some(map) = data.as_object() else {
        return out.child(text(data));
    };
    for (k, v) in map {
        if k == "state" {
            if let Some(profile) = v["profile"].as_object() {
                for (title, path) in [
                    ("经验", "/profile/progress/xp"),
                    ("强化", "/profile/progress/enhancement"),
                    ("气功", "/profile/progress/qigong"),
                    ("武器", "/profile/weapon"),
                    ("背包", "/profile/bag/slots"),
                    ("当前任务", "/profile/quests/active"),
                ] {
                    if let Some(item) = v.pointer(path) {
                        out = out.child(pair(title, text(item), cx))
                    }
                }
                for (key, val) in profile {
                    if !val.is_object() && !val.is_array() {
                        out = out.child(pair(caption(key), display(key, val), cx))
                    }
                }
            }
            continue;
        }
        if matches!(k.as_str(), "原值" | "新值") && data["新值"].is_array() {
            continue;
        }
        if v.is_object() && !v.as_object().unwrap().is_empty() {
            out = out
                .child(
                    div()
                        .pt_2()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(caption(k).to_owned()),
                )
                .child(summary(v, cx))
        } else if k == "actors" && v.as_array().is_some_and(|l| l.len() > 20) {
            out = out.child(pair(
                "名单",
                format!("{} 人，展开原始数据查看", v.as_array().unwrap().len()),
                cx,
            ))
        } else {
            out = out.child(pair(caption(k), display(k, v), cx))
        }
    }
    out
}
fn pair(k: &str, v: String, cx: &App) -> Div {
    h_flex()
        .items_start()
        .gap_2()
        .p_2()
        .rounded_md()
        .bg(cx.theme().sidebar)
        .child(
            div()
                .w(px(128.))
                .text_color(cx.theme().muted_foreground)
                .child(k.to_owned()),
        )
        .child(div().flex_1().min_w_0().child(v))
}
fn choices(input: &Field, options: &[&'static str], cx: &mut Context<Console>) -> Div {
    let mut line = h_flex().gap_1().flex_wrap();
    for (i, &code) in options.iter().enumerate() {
        let field = input.clone();
        let name = match code {
            "true" => "开放",
            "false" => "关闭",
            _ => presentation::label(code),
        };
        line = line.child(button(
            cx,
            ("choose", i),
            name,
            value(input, cx) == code,
            move |_, w, cx| set(&field, code, w, cx),
        ))
    }
    line
}
