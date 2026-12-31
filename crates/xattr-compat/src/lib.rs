//! gpui 0.2 的 zed-async-tar 只调用 set。新版 libc 已删除 0.2.3 使用的 Linux ENOATTR。
#[cfg(unix)]
pub use xattr_current::set;
