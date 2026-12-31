use super::*;
use gpui_component::scroll::{Scrollbar, ScrollbarShow};

impl Console {
    pub(super) fn dialog_open(&self) -> bool {
        self.action.is_some() || self.detail.is_some()
    }

    pub(super) fn show_detail(&mut self, title: &'static str, data: Value) {
        self.dialog_scroll = ScrollHandle::new();
        self.detail = Some((title, data));
    }

    fn close_dialog(&mut self) {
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
            f = f.child("目标 ID").child(Input::new(&self.target))
        }
        for (k, input) in labels(op).iter().zip(&self.params) {
            f = f.child(
                v_flex()
                    .gap_1()
                    .child(div().text_sm().child(*k))
                    .child(Input::new(input)),
            )
        }
        if matches!(op, "mail" | "notice" | "activity" | "reward" | "daily") {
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
        let fields = self.params.iter().map(|v| value(v, cx)).collect::<Vec<_>>();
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
        let mut footer =
            h_flex()
                .flex_none()
                .gap_2()
                .px_5()
                .py_3()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(div().flex_1().min_w_0().truncate().text_sm().child(
                    if self.action.is_some() {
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
                body = body.child(summary(&self.preview["summary"], cx));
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
            body = body.child(summary(data, cx));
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

fn summary(data: &Value, cx: &App) -> Div {
    let mut rows = v_flex().gap_2().flex_none().w_full().text_sm();
    let Some(map) = data.as_object() else {
        return rows.child(text(data));
    };
    for (key, value) in map {
        rows = rows.child(
            v_flex()
                .flex_none()
                .gap_1()
                .p_3()
                .rounded_md()
                .bg(cx.theme().sidebar)
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(title(key).to_owned()),
                )
                .child(div().w_full().child(text(value))),
        );
    }
    rows
}
