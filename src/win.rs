//! Kuşların ve arayüzün ortak kullandığı küçük Windows yardımcıları.

use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::{LibraryLoader::GetModuleHandleW, Registry::*, Threading::*},
    UI::WindowsAndMessaging::*,
};

pub const CLASS: &str = "HuginnMuninnKus";
pub const CORE_TITLE: &str = "HuginnMuninnCekirdek";
pub const MSG_TRAY: u32 = WM_APP + 1;
pub const MSG_RELOAD: u32 = WM_APP + 2;
pub const MSG_OPEN: u32 = WM_APP + 3;
pub const MSG_QUIT: u32 = WM_APP + 4;
/// wparam: 0 Huginn, 1 Muninn
pub const MSG_CAW: u32 = WM_APP + 5;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(null()) }
}

/// Süreçler arası kilit; kapsam bitince bırakılır.
pub struct NamedLock(HANDLE);
impl NamedLock {
    pub fn acquire(name: &[u16]) -> Self {
        unsafe {
            let h = CreateMutexW(null(), 0, name.as_ptr());
            if !h.is_null() {
                WaitForSingleObject(h, 5000);
            }
            Self(h)
        }
    }
}
impl Drop for NamedLock {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                ReleaseMutex(self.0);
                CloseHandle(self.0);
            }
        }
    }
}

/// Uygulama zaten açıksa false döner. Tutamaç süreç bitene kadar açık kalır.
pub fn claim_single_instance() -> bool {
    unsafe {
        // Ayrı veri klasörüyle açılan deneme kopyası asıl uygulamaya takılmasın.
        let test = if std::env::var_os("HUGINN_VERI").is_some() { "Deneme" } else { "" };
        CreateMutexW(null(), 0, wide(&format!("Local\\HuginnMuninnTek{test}")).as_ptr());
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}

pub fn tell_core(msg: u32, w: usize) -> bool {
    unsafe {
        let h = FindWindowW(wide(CLASS).as_ptr(), wide(CORE_TITLE).as_ptr());
        !h.is_null() && PostMessageW(h, msg, w, 0) != 0
    }
}

pub fn find_title(title: &str) -> Option<HWND> {
    let h = unsafe { FindWindowW(null(), wide(title).as_ptr()) };
    (!h.is_null()).then_some(h)
}

/// Piksel tasarım köşeli durur; Windows'un yuvarlatmasını ve çerçevesini kapat.
pub fn style_window(h: HWND) {
    unsafe {
        let set = |attr: i32, v: u32| {
            DwmSetWindowAttribute(h, attr as u32, &v as *const u32 as _, 4);
        };
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
        set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND as u32);
        set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
    }
}

/// Kenar boşlukları hariç kullanılabilir ekran alanı (görev çubuğu dışı).
pub fn work_area() -> RECT {
    let mut r = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut _ as _, 0) };
    r
}

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_NAME: &str = "HuginnMuninn";
pub fn autostart() -> bool {
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(RUN_NAME).as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut())
            == ERROR_SUCCESS
    }
}
pub fn set_autostart(on: bool) -> bool {
    unsafe {
        if on {
            let Ok(exe) = std::env::current_exe() else { return false };
            let v = wide(&format!("\"{}\" --sessiz", exe.display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(RUN_NAME).as_ptr(), REG_SZ, v.as_ptr() as _, (v.len() * 2) as u32)
                == ERROR_SUCCESS
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(RUN_NAME).as_ptr()) == ERROR_SUCCESS
        }
    }
}

/// Saydam, en üstte duran, odağı çalmayan pencere.
pub struct Layer {
    pub hwnd: HWND,
    dc: HDC,
    bmp: HBITMAP,
    bits: *mut u32,
    pub w: i32,
    pub h: i32,
}
impl Layer {
    pub fn new(id: isize) -> Self {
        Self::with_style(id, 0)
    }
    /// Yalnızca görünen katman: tıklamalar altındaki pencereye geçer.
    pub fn click_through() -> Self {
        Self::with_style(-1, WS_EX_TRANSPARENT)
    }
    fn with_style(id: isize, extra: u32) -> Self {
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | extra,
                wide(CLASS).as_ptr(),
                wide("").as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance(),
                null(),
            );
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, id);
            Self { hwnd, dc: CreateCompatibleDC(null_mut()), bmp: null_mut(), bits: null_mut(), w: 0, h: 0 }
        }
    }
    pub fn resize(&mut self, w: i32, h: i32) {
        if (w, h) == (self.w, self.h) {
            return;
        }
        unsafe {
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bmp = CreateDIBSection(self.dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bmp.is_null(), "çizim alanı açılamadı");
            SelectObject(self.dc, bmp as _);
            if !self.bmp.is_null() {
                DeleteObject(self.bmp as _);
            }
            (self.bmp, self.bits, self.w, self.h) = (bmp, bits as *mut u32, w, h);
        }
    }
    pub fn pixels(&mut self) -> &mut [u32] {
        if self.bits.is_null() {
            return &mut [];
        }
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize)
        }
    }
    pub fn dc(&self) -> HDC {
        self.dc
    }
    pub fn present(&self, x: i32, y: i32) {
        self.present_alpha(x, y, 255);
    }
    pub fn present_alpha(&self, x: i32, y: i32, alpha: u8) {
        unsafe {
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(
                self.hwnd,
                null_mut(),
                &POINT { x, y },
                &SIZE { cx: self.w, cy: self.h },
                self.dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }
    pub fn move_to(&self, x: i32, y: i32) {
        unsafe { SetWindowPos(self.hwnd, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }
    pub fn show(&self, on: bool) {
        unsafe { ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
    }
    pub fn raise(&self) {
        unsafe { SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE) };
    }
}
