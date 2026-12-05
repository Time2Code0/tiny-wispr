//! App icons read from the app's `.exe`.

use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, HBITMAP,
    ReleaseDC,
};
use windows_sys::Win32::Storage::FileSystem::SearchPathW;
use windows_sys::Win32::System::ProcessStatus::K32EnumProcesses;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::UI::Shell::SHDefExtractIconW;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

use super::{read_string, wide};
use crate::icons::{ICON_SIZE, rgba_from_bgra};

/// The icon of the app whose program file is named `exe`, at
/// [`ICON_SIZE`] pixels, as PNG.
pub(crate) fn icon_png(exe: &str) -> Option<Vec<u8>> {
    let path = exe_path(exe)?;
    let rgba = icon_pixels(&path)?;
    encode_png(&rgba)
}

/// Where `exe` is: a running process's program file, the App Paths entry
/// installers write, or a folder on `PATH`.
fn exe_path(exe: &str) -> Option<PathBuf> {
    running_exe(exe)
        .or_else(|| app_paths_exe(exe))
        .or_else(|| search_path(exe))
}

fn running_exe(exe: &str) -> Option<PathBuf> {
    let mut pids = vec![0_u32; 4096];
    let mut needed = 0;
    let bytes = u32::try_from(pids.len() * 4).unwrap_or(u32::MAX);
    // SAFETY: `pids` holds `bytes` bytes.
    if unsafe { K32EnumProcesses(pids.as_mut_ptr(), bytes, &mut needed) } == 0 {
        return None;
    }
    pids.truncate(usize::try_from(needed).unwrap_or_default() / 4);
    pids.into_iter().find_map(|pid| {
        let path = process_exe(pid)?;
        let name = path.file_name()?.to_string_lossy().to_lowercase();
        (name == exe.to_lowercase()).then_some(path)
    })
}

/// The program file of process `pid`.
pub(super) fn process_exe(pid: u32) -> Option<PathBuf> {
    use windows_sys::Win32::System::Threading::{PROCESS_NAME_WIN32, QueryFullProcessImageNameW};
    // SAFETY: plain queries; the process handle is closed below.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buffer = [0_u16; 1024];
        let mut size = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        let ok =
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut size);
        CloseHandle(process);
        if ok == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buffer[..usize::try_from(size).unwrap_or_default()]);
        Some(PathBuf::from(path))
    }
}

fn app_paths_exe(exe: &str) -> Option<PathBuf> {
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{exe}");
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .filter_map(|root| read_string(root, &key, ""))
        .map(|path| PathBuf::from(path.trim().trim_matches('"')))
        .find(|path| path.is_file())
}

fn search_path(exe: &str) -> Option<PathBuf> {
    let mut buffer = vec![0_u16; 1024];
    let size = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
    // SAFETY: a valid wide string and an output buffer of `size` chars.
    let len = unsafe {
        SearchPathW(
            std::ptr::null(),
            wide(exe).as_ptr(),
            std::ptr::null(),
            size,
            buffer.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    };
    let len = usize::try_from(len)
        .ok()
        .filter(|&n| n > 0 && n < buffer.len())?;
    Some(PathBuf::from(String::from_utf16_lossy(&buffer[..len])))
}

/// The first icon in `path`, [`ICON_SIZE`] pixels square, as RGBA.
fn icon_pixels(path: &Path) -> Option<Vec<u8>> {
    let file = wide(&path.to_string_lossy());
    let mut icon: HICON = std::ptr::null_mut();
    // SAFETY: a valid wide string; only the large icon is asked for.
    let status = unsafe {
        SHDefExtractIconW(
            file.as_ptr(),
            0,
            0,
            &mut icon,
            std::ptr::null_mut(),
            ICON_SIZE,
        )
    };
    if status != 0 || icon.is_null() {
        return None;
    }
    let mut info = ICONINFO::default();
    // SAFETY: `icon` is valid until destroyed below.
    let ok = unsafe { GetIconInfo(icon, &mut info) } != 0;
    // SAFETY: `info` holds its own copies of the bitmaps.
    unsafe { DestroyIcon(icon) };
    if !ok {
        return None;
    }
    let color = bitmap_bgra(info.hbmColor);
    let mask = bitmap_bgra(info.hbmMask);
    // SAFETY: GetIconInfo made these bitmaps for us to delete.
    unsafe {
        DeleteObject(info.hbmColor);
        DeleteObject(info.hbmMask);
    }
    Some(rgba_from_bgra(color?, &mask.unwrap_or_default()))
}

/// The bitmap's pixels as top-down BGRA, [`ICON_SIZE`] square.
fn bitmap_bgra(bitmap: HBITMAP) -> Option<Vec<u8>> {
    if bitmap.is_null() {
        return None;
    }
    let side = i32::try_from(ICON_SIZE).ok()?;
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).ok()?,
            biWidth: side,
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    };
    let mut pixels = vec![0_u8; usize::try_from(ICON_SIZE * ICON_SIZE * 4).ok()?];
    // SAFETY: the screen DC is released below; `pixels` holds the rows
    // `info` describes.
    let rows = unsafe {
        let dc = GetDC(std::ptr::null_mut());
        let rows = GetDIBits(
            dc,
            bitmap,
            0,
            ICON_SIZE,
            pixels.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(std::ptr::null_mut(), dc);
        rows
    };
    (rows == side).then_some(pixels)
}

fn encode_png(rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, ICON_SIZE, ICON_SIZE);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
        writer.finish().ok()?;
    }
    Some(out)
}
