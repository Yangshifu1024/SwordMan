//! Keep browser saves in the same JSON format as the native files.
use std::{io, path::Path};
use web_sys::Storage;

fn storage() -> io::Result<Storage> {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .ok_or_else(|| io::Error::other("浏览器未允许本地存储"))
}

pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    storage()?
        .get_item(&path.to_string_lossy())
        .map_err(|_| io::Error::other("无法读取浏览器存储"))?
        .map(String::into_bytes)
        .ok_or_else(|| io::ErrorKind::NotFound.into())
}

pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let json = std::str::from_utf8(bytes).map_err(io::Error::other)?;
    storage()?
        .set_item(&path.to_string_lossy(), json)
        .map_err(|_| io::Error::other("浏览器存储空间不足或不可写"))
}
