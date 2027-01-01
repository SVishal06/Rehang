//! Reading and changing the Windows wallpaper.
use crate::model::{now_ms, Fit};
use std::{fs, path::{Path, PathBuf}};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETDESKWALLPAPER, SPI_SETDESKWALLPAPER,
};
use winreg::{enums::*, RegKey};

const REFUSED: &str = "Windows didn't accept the wallpaper. A work or school policy may be blocking changes.";

pub fn current() -> String {
    let mut buf = [0u16; 1024];
    // SAFETY: the buffer outlives the call and its real length is passed along.
    let ok = unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, buf.len() as u32, buf.as_mut_ptr().cast(), 0) };
    if ok == 0 { return String::new() }
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn key(access: u32) -> Result<RegKey, String> {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags("Control Panel\\Desktop", access).map_err(|_| REFUSED.to_string())
}

pub struct Snapshot { path: String, style: String, tile: String }
impl Snapshot {
    /// What is on the desktop now. Spotlight and slideshows have no lasting file, so Windows' own copy is kept.
    pub fn take(keep_in: &Path) -> Result<Self, String> {
        let k = key(KEY_READ)?;
        let read = |name: &str| k.get_value::<String, _>(name).unwrap_or_else(|_| "0".into());
        let mut path = current();
        if path.is_empty() || !Path::new(&path).exists() {
            let copy = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Microsoft/Windows/Themes/TranscodedWallpaper");
            let kept = keep_in.join(format!("before-{}.jpg", now_ms()));
            if fs::copy(copy, &kept).is_ok() { path = kept.to_string_lossy().into_owned() }
        }
        Ok(Self { path, style: read("WallpaperStyle"), tile: read("TileWallpaper") })
    }
    pub fn restore(&self) -> Result<(), String> { put(&self.path, &self.style, &self.tile) }
}

fn put(path: &str, style: &str, tile: &str) -> Result<(), String> {
    let k = key(KEY_WRITE)?;
    k.set_value("WallpaperStyle", &style).map_err(|_| REFUSED)?;
    k.set_value("TileWallpaper", &tile).map_err(|_| REFUSED)?;
    let mut wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    // SAFETY: `wide` is NUL-terminated and outlives the call.
    let ok = unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, wide.as_mut_ptr().cast(), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
    if ok == 0 { Err(REFUSED.into()) } else { Ok(()) }
}

pub fn set(path: &Path, fit: Fit) -> Result<(), String> {
    let style = match fit { Fit::Fill => "10", Fit::Fit => "6", Fit::Stretch => "2", Fit::Center => "0" };
    put(&path.to_string_lossy(), style, "0")
}
