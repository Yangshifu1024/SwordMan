use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

pub struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        // 标题栏组件按路径加载系统按钮。
        let control = match path {
            "admin.png" => return Ok(Some(Cow::Borrowed(include_bytes!("../assets/admin.png")))),
            "icons/window-minimize.svg" => Some("M4 12H20"),
            "icons/window-maximize.svg" => Some("M5 5H19V19H5Z"),
            "icons/window-restore.svg" => Some("M8 8V4H20V16H16M4 8H16V20H4Z"),
            "icons/window-close.svg" => Some("M5 5L19 19M19 5L5 19"),
            _ => None,
        };
        let Some(d) = control.or_else(|| {
            path.strip_prefix("nav-")
                .and_then(|i| i.parse::<usize>().ok())
                .and_then(|i| PATHS.get(i).copied())
        }) else {
            return Ok(None);
        };
        Ok(Some(Cow::Owned(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="{d}"/></svg>"#).into_bytes())))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}
const PATHS: &[&str] = &[
    "M3 4h18v6H3zM3 14h18v6H3zM7 7h1M7 17h1",
    "M3 3h7v9H3zM14 3h7v5h-7zM3 16h7v5H3zM14 12h7v9h-7z",
    "M15 20v-2a5 5 0 0 0-5-5H7a5 5 0 0 0-5 5v2M12 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0M16 4q6 4 0 7m1 3q5 0 5 6",
    "M4 3h16v18H4zM8 16q4-6 8 0M15 9a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
    "M2 12h5l3-8 4 16 3-8h5",
    "M2 5l7-3 6 3 7-3v17l-7 3-6-3-7 3zM9 2v17m6-14v17",
    "M3 6l6-4m-6 4h18v14H3zM21 11h-7v5h7M17 13.5h1",
    "M3 9h5l12-5v16L8 15H3zM8 9v6l2 6H6l-2-6",
    "M4 4v16h17M8 15l5-7 3 3 5-6",
    "M4 3h14v8M4 3v18h8M8 7h6m-6 4h3m9 5a4 4 0 1 1-8 0 4 4 0 1 1 8 0m-1 3 3 3",
    "M12 2l9 4v6q0 6-9 10-9-4-9-10V6zM8 12l3 3 5-6",
    "M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15m-9 4v7m4-7v7",
    "M3 6h6m4 0h8M3 12h11m4 0h3M3 18h3m4 0h11M9 4h4v4H9zM14 10h4v4h-4zM6 16h4v4H6z",
    "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6",
    "M20 8a9 9 0 1 0 0 8M20 3v6h-6",
    "M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5",
    "M3 6h18M3 12h18M3 18h18",
    "M20 15A9 9 0 0 1 9 3a9 9 0 1 0 11 12",
    "M12 2a10 10 0 1 1 0 20 10 10 0 1 1 0-20M9 9a3 3 0 1 1 4 3l-1 2m0 3v.2",
];

// 显式使用内嵌资源，避免文件名被 GPUI 解析成网络地址。
pub fn logo() -> gpui::Img {
    gpui::img(gpui::ImageSource::Resource(gpui::Resource::Embedded(
        "admin.png".into(),
    )))
}
