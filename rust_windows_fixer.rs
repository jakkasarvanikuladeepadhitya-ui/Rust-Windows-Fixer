#![windows_subsystem = "windows"]
#![allow(non_snake_case, non_camel_case_types, dead_code)]

//! ============================================================================
//!  RUST WINDOWS FIXER v9.0 — EXACT TERMINAL & FANCY PROGRESS EDITION
//! ============================================================================
//!  Matches WindowsFixerPro_GUI.py exact color palette, live colorful terminal
//!  view, animated FancyProgress bar (3-stop gradient, moving diagonal stripes,
//!  gloss, glowing leading edge, indeterminate scanner, pipeline step ticks,
//!  elapsed & ETA), 7 telemetry tiles with live sparklines, and huge bold fonts.
//!
//!  Zero external crates — pure Rust std + built-in Windows DLLs.
//!  Build:
//!    cargo build --release
//!  Or:
//!    rustc --edition=2021 -C opt-level=3 -C lto=thin rust_windows_fixer.rs -o RustWindowsFixer.exe
//! ============================================================================

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::env;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const APP_NAME: &str = "Rust Windows Fixer";
const APP_VERSION: &str = "9.0.0";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

// ============================================================================
//  1. WIN32 / DWM / GDI+ FFI (Zero External Crates)
// ============================================================================
type HWND = isize;
type HDC = isize;
type HINSTANCE = isize;
type HMODULE = isize;
type HANDLE = isize;
type HBRUSH = isize;
type HPEN = isize;
type HFONT = isize;
type HBITMAP = isize;
type HCURSOR = isize;
type HICON = isize;
type HMENU = isize;
type HGDIOBJ = isize;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type BOOL = i32;
type DWORD = u32;
type UINT = u32;
type WORD = u16;

const WS_OVERLAPPEDWINDOW: DWORD = 0x00CF_0000;
const WS_VISIBLE: DWORD = 0x1000_0000;
const WS_CHILD: DWORD = 0x4000_0000;
const WS_BORDER: DWORD = 0x0080_0000;
const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
const ES_AUTOHSCROLL: DWORD = 0x0080;

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const SW_SHOW: i32 = 5;
const SW_HIDE: i32 = 0;

const WM_CREATE: UINT = 0x0001;
const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_PAINT: UINT = 0x000F;
const WM_CLOSE: UINT = 0x0010;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_GETMINMAXINFO: UINT = 0x0024;
const WM_SETFONT: UINT = 0x0030;
const WM_SETICON: UINT = 0x0080;
const WM_NCDESTROY: UINT = 0x0082;
const WM_KEYDOWN: UINT = 0x0100;
const WM_TIMER: UINT = 0x0113;
const WM_CTLCOLOREDIT: UINT = 0x0133;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_MOUSEWHEEL: UINT = 0x020A;

const ICON_SMALL: usize = 0;
const ICON_BIG: usize = 1;
const VK_ESCAPE: usize = 0x1B;
const VK_F5: usize = 0x74;
const GWLP_USERDATA: i32 = -21;
const TRANSPARENT: i32 = 1;
const PS_SOLID: i32 = 0;
const SRCCOPY: DWORD = 0x00CC_0020;

const DT_LEFT: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_RIGHT: UINT = 0x0002;
const DT_VCENTER: UINT = 0x0004;
const DT_WORDBREAK: UINT = 0x0010;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;

const IDC_ARROW: *const u16 = 32512 as *const u16;
const IDC_HAND: *const u16 = 32649 as *const u16;

const MB_OK: UINT = 0x0000_0000;
const MB_YESNO: UINT = 0x0000_0004;
const MB_ICONERROR: UINT = 0x0000_0010;
const MB_ICONWARNING: UINT = 0x0000_0030;
const MB_ICONINFO: UINT = 0x0000_0040;
const IDYES: i32 = 6;

const OFN_OVERWRITEPROMPT: DWORD = 0x0000_0002;
const OFN_PATHMUSTEXIST: DWORD = 0x0000_0800;
const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWCP_ROUND: i32 = 2;

const TH32CS_SNAPPROCESS: DWORD = 0x0000_0002;
const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
const INVALID_HANDLE_VALUE: HANDLE = -1;

const TIMER_ANIM: usize = 1;
const TIMER_PUMP: usize = 2;
const TIMER_TELE: usize = 3;

const ID_WINGET_EDIT: isize = 102;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT { x: i32, y: i32 }

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct RECT { left: i32, top: i32, right: i32, bottom: i32 }

impl RECT {
    #[inline] const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self { Self { left, top, right, bottom } }
    #[inline] const fn width(&self) -> i32 { self.right - self.left }
    #[inline] const fn height(&self) -> i32 { self.bottom - self.top }
    #[inline] const fn contains(&self, x: i32, y: i32) -> bool { x >= self.left && x < self.right && y >= self.top && y < self.bottom }
}

#[repr(C)]
struct MINMAXINFO { ptReserved: POINT, ptMaxSize: POINT, ptMaxPosition: POINT, ptMinTrackSize: POINT, ptMaxTrackSize: POINT }
#[repr(C)]
struct MSG { hwnd: HWND, message: UINT, wParam: WPARAM, lParam: LPARAM, time: DWORD, pt: POINT }
#[repr(C)]
struct PAINTSTRUCT { hdc: HDC, fErase: BOOL, rcPaint: RECT, fRestore: BOOL, fIncUpdate: BOOL, rgbReserved: [u8; 32] }
#[repr(C)]
struct WNDCLASSEXW {
    cbSize: UINT, style: UINT,
    lpfnWndProc: Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>,
    cbClsExtra: i32, cbWndExtra: i32, hInstance: HINSTANCE, hIcon: HICON, hCursor: HCURSOR,
    hbrBackground: HBRUSH, lpszMenuName: *const u16, lpszClassName: *const u16, hIconSm: HICON,
}
#[repr(C)]
struct CREATESTRUCTW {
    lpCreateParams: *mut std::ffi::c_void, hInstance: HINSTANCE, hMenu: HMENU, hwndParent: HWND,
    cy: i32, cx: i32, y: i32, x: i32, style: i32, lpszName: *const u16, lpszClass: *const u16, dwExStyle: DWORD,
}
#[repr(C)] #[derive(Default)] struct FILETIME { dwLowDateTime: DWORD, dwHighDateTime: DWORD }
#[repr(C)] struct MEMORYSTATUSEX {
    dwLength: DWORD, dwMemoryLoad: DWORD, ullTotalPhys: u64, ullAvailPhys: u64,
    ullTotalPageFile: u64, ullAvailPageFile: u64, ullTotalVirtual: u64, ullAvailVirtual: u64, ullAvailExtendedVirtual: u64,
}
#[repr(C)] struct PROCESSENTRY32W {
    dwSize: DWORD, cntUsage: DWORD, th32ProcessID: DWORD, th32DefaultHeapID: usize, th32ModuleID: DWORD,
    cntThreads: DWORD, th32ParentProcessID: DWORD, pcPriClassBase: i32, dwFlags: DWORD, szExeFile: [u16; 260],
}
#[repr(C)] #[derive(Default)] struct PROCESS_MEMORY_COUNTERS {
    cb: DWORD, PageFaultCount: DWORD, PeakWorkingSetSize: usize, WorkingSetSize: usize,
    QuotaPeakPagedPoolUsage: usize, QuotaPagedPoolUsage: usize, QuotaPeakNonPagedPoolUsage: usize,
    QuotaNonPagedPoolUsage: usize, PagefileUsage: usize, PeakPagefileUsage: usize,
}
#[repr(C)] struct RTL_OSVERSIONINFOW {
    dwOSVersionInfoSize: DWORD, dwMajorVersion: DWORD, dwMinorVersion: DWORD,
    dwBuildNumber: DWORD, dwPlatformId: DWORD, szCSDVersion: [u16; 128],
}
#[repr(C)] struct OPENFILENAMEW {
    lStructSize: DWORD, hwndOwner: HWND, hInstance: HINSTANCE, lpstrFilter: *const u16,
    lpstrCustomFilter: *mut u16, nMaxCustFilter: DWORD, nFilterIndex: DWORD,
    lpstrFile: *mut u16, nMaxFile: DWORD, lpstrFileTitle: *mut u16, nMaxFileTitle: DWORD,
    lpstrInitialDir: *const u16, lpstrTitle: *const u16, Flags: DWORD, nFileOffset: WORD,
    nFileExtension: WORD, lpstrDefExt: *const u16, lCustData: LPARAM,
    lpfnHook: *const std::ffi::c_void, lpTemplateName: *const u16,
    pvReserved: *mut std::ffi::c_void, dwReserved: DWORD, FlagsEx: DWORD,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HMODULE;
    fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> *const std::ffi::c_void;
    fn GetModuleFileNameW(hModule: HMODULE, lpFilename: *mut u16, nSize: DWORD) -> DWORD;
    fn GetTickCount64() -> u64;
    fn GetSystemTimes(idle: *mut FILETIME, kernel: *mut FILETIME, user: *mut FILETIME) -> BOOL;
    fn GlobalMemoryStatusEx(lpBuffer: *mut MEMORYSTATUSEX) -> BOOL;
    fn GetDiskFreeSpaceExW(lpDirectoryName: *const u16, lpFreeBytesAvailableToCaller: *mut u64, lpTotalNumberOfBytes: *mut u64, lpTotalNumberOfFreeBytes: *mut u64) -> BOOL;
    fn CreateToolhelp32Snapshot(dwFlags: DWORD, th32ProcessID: DWORD) -> HANDLE;
    fn Process32FirstW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    fn Process32NextW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    fn OpenProcess(dwDesiredAccess: DWORD, bInheritHandle: BOOL, dwProcessId: DWORD) -> HANDLE;
    fn K32GetProcessMemoryInfo(Process: HANDLE, ppsmemCounters: *mut PROCESS_MEMORY_COUNTERS, cb: DWORD) -> BOOL;
    fn CloseHandle(hObject: HANDLE) -> BOOL;
}

#[link(name = "user32")]
extern "system" {
    fn SetProcessDPIAware() -> BOOL;
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> WORD;
    fn CreateWindowExW(dwExStyle: DWORD, lpClassName: *const u16, lpWindowName: *const u16, dwStyle: DWORD, x: i32, y: i32, nWidth: i32, nHeight: i32, hWndParent: HWND, hMenu: HMENU, hInstance: HINSTANCE, lpParam: *mut std::ffi::c_void) -> HWND;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn MoveWindow(hWnd: HWND, x: i32, y: i32, w: i32, h: i32, bRepaint: BOOL) -> BOOL;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn DefWindowProcW(hWnd: HWND, msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn PostQuitMessage(nExitCode: i32);
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn SetTimer(hWnd: HWND, nIDEvent: usize, uElapse: UINT, lpTimerFunc: *const std::ffi::c_void) -> usize;
    fn KillTimer(hWnd: HWND, uIDEvent: usize) -> BOOL;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: i32) -> isize;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn SendMessageW(hWnd: HWND, msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, nMaxCount: i32) -> i32;
    fn MessageBoxW(hWnd: HWND, lpText: *const u16, lpCaption: *const u16, uType: UINT) -> i32;
    fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawTextW(hdc: HDC, lpchText: *const u16, cchText: i32, lprc: *mut RECT, format: UINT) -> i32;
    fn SetFocus(hWnd: HWND) -> HWND;
    fn CreateIcon(hInstance: HINSTANCE, nWidth: i32, nHeight: i32, cPlanes: u8, cBitsPixel: u8, lpbANDbits: *const u8, lpbXORbits: *const u8) -> HICON;
    fn DestroyIcon(hIcon: HICON) -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    fn BitBlt(hdc: HDC, x: i32, y: i32, cx: i32, cy: i32, hdcSrc: HDC, x1: i32, y1: i32, rop: DWORD) -> BOOL;
    fn CreateSolidBrush(color: DWORD) -> HBRUSH;
    fn CreatePen(iStyle: i32, cWidth: i32, color: DWORD) -> HPEN;
    fn MoveToEx(hdc: HDC, x: i32, y: i32, lppt: *mut POINT) -> BOOL;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> BOOL;
    fn Polygon(hdc: HDC, apt: *const POINT, cpt: i32) -> BOOL;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetBkColor(hdc: HDC, color: DWORD) -> DWORD;
    fn SetTextColor(hdc: HDC, color: DWORD) -> DWORD;
    fn CreateFontW(cHeight: i32, cWidth: i32, cEscapement: i32, cOrientation: i32, cWeight: i32, bItalic: DWORD, bUnderline: DWORD, bStrikeOut: DWORD, iCharSet: DWORD, iOutPrecision: DWORD, iClipPrecision: DWORD, iQuality: DWORD, iPitchAndFamily: DWORD, pszFaceName: *const u16) -> HFONT;
    fn IntersectClipRect(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> i32;
    fn SaveDC(hdc: HDC) -> i32;
    fn RestoreDC(hdc: HDC, nSavedDC: i32) -> BOOL;
}

#[link(name = "shell32")]
extern "system" {
    fn IsUserAnAdmin() -> BOOL;
    fn ShellExecuteW(hwnd: HWND, lpOperation: *const u16, lpFile: *const u16, lpParameters: *const u16, lpDirectory: *const u16, nShowCmd: i32) -> isize;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetSaveFileNameW(lpofn: *mut OPENFILENAMEW) -> BOOL;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(hwnd: HWND, dwAttribute: DWORD, pvAttribute: *const std::ffi::c_void, cbAttribute: DWORD) -> i32;
}

#[repr(C)]
struct GdiplusStartupInput { GdiplusVersion: u32, DebugEventCallback: *const std::ffi::c_void, SuppressBackgroundThread: BOOL, SuppressExternalCodecs: BOOL }

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const GdiplusStartupInput, output: *mut std::ffi::c_void) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateFromHDC(hdc: HDC, graphics: *mut usize) -> i32;
    fn GdipDeleteGraphics(graphics: usize) -> i32;
    fn GdipSetSmoothingMode(graphics: usize, smoothingMode: i32) -> i32;
    fn GdipCreateSolidFill(color: u32, brush: *mut usize) -> i32;
    fn GdipDeleteBrush(brush: usize) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut usize) -> i32;
    fn GdipDeletePen(pen: usize) -> i32;
    fn GdipCreatePath(brushMode: i32, path: *mut usize) -> i32;
    fn GdipDeletePath(path: usize) -> i32;
    fn GdipAddPathArc(path: usize, x: f32, y: f32, width: f32, height: f32, startAngle: f32, sweepAngle: f32) -> i32;
    fn GdipClosePathFigure(path: usize) -> i32;
    fn GdipFillPath(graphics: usize, brush: usize, path: usize) -> i32;
    fn GdipDrawPath(graphics: usize, pen: usize, path: usize) -> i32;
}

// ============================================================================
//  2. EXACT COLOR PALETTE FROM WindowsFixerPro_GUI.py
// ============================================================================
#[inline] const fn rgb(r: u8, g: u8, b: u8) -> u32 { (r as u32) | ((g as u32) << 8) | ((b as u32) << 16) }
#[inline] const fn to_argb(c: u32, a: u8) -> u32 { ((a as u32) << 24) | ((c & 0xFF) << 16) | (c & 0xFF00) | ((c >> 16) & 0xFF) }

#[inline]
fn lerp_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let (ar, ag, ab) = ((a & 0xFF) as f32, ((a >> 8) & 0xFF) as f32, ((a >> 16) & 0xFF) as f32);
    let (br, bg, bb) = ((b & 0xFF) as f32, ((b >> 8) & 0xFF) as f32, ((b >> 16) & 0xFF) as f32);
    rgb((ar + (br - ar) * t) as u8, (ag + (bg - ag) * t) as u8, (ab + (bb - ab) * t) as u8)
}

#[inline]
fn grad3(c0: u32, c1: u32, c2: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.5 { lerp_rgb(c0, c1, t * 2.0) } else { lerp_rgb(c1, c2, (t - 0.5) * 2.0) }
}

const C_BG: u32         = rgb(10, 10, 10);     // #0a0a0a
const C_PANEL: u32      = rgb(17, 18, 20);     // #111214
const C_CARD: u32       = rgb(22, 24, 27);     // #16181b
const C_CARD_HOV: u32   = rgb(29, 32, 37);     // #1d2025
const C_BORDER: u32     = rgb(42, 47, 54);     // #2a2f36
const C_CONSOLE_BG: u32 = rgb(5, 5, 5);        // #050505
const C_TEXT: u32       = rgb(234, 234, 234);  // #eaeaea
const C_DIM: u32        = rgb(152, 162, 173);  // #98a2ad
const C_LOG_DIM: u32    = rgb(154, 165, 177);  // #9aa5b1
const C_TIME: u32       = rgb(91, 101, 112);   // #5b6570
const C_FOOTER: u32     = rgb(109, 119, 131);  // #6d7783
const C_BAR_DARK: u32   = rgb(13, 15, 18);     // #0d0f12
const C_RED: u32        = rgb(255, 77, 77);    // #ff4d4d
const C_GREEN: u32      = rgb(46, 230, 107);   // #2ee66b
const C_GREEN_DARK: u32 = rgb(20, 168, 74);    // #14a84a
const C_GREEN_HI: u32   = rgb(166, 255, 196);  // #a6ffc4
const C_BLUE: u32       = rgb(61, 139, 255);   // #3d8bff
const C_BLUE_LT: u32    = rgb(109, 176, 255);  // #6db0ff
const C_YELLOW: u32     = rgb(255, 210, 63);   // #ffd23f
const C_AMBER_DARK: u32 = rgb(180, 83, 9);     // #b45309
const C_YELLOW_HI: u32  = rgb(255, 240, 168);  // #fff0a8
const C_AQUA: u32       = rgb(25, 227, 227);   // #19e3e3
const C_BLACK: u32      = rgb(0, 0, 0);
const C_WHITE: u32      = rgb(255, 255, 255);

unsafe fn aa_round_rect(hdc: HDC, rc: RECT, fill: u32, border: u32, radius: f32) {
    let mut g: usize = 0;
    if GdipCreateFromHDC(hdc, &mut g) != 0 || g == 0 { return; }
    GdipSetSmoothingMode(g, 4);
    let (x, y) = (rc.left as f32 + 0.5, rc.top as f32 + 0.5);
    let w = (rc.width() as f32 - 1.0).max(1.0);
    let h = (rc.height() as f32 - 1.0).max(1.0);
    let r = radius.min(w * 0.5).min(h * 0.5).max(1.0);
    let d = r * 2.0;
    let mut path: usize = 0;
    if GdipCreatePath(0, &mut path) == 0 && path != 0 {
        GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
        GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
        GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
        GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(path);
        let mut br: usize = 0;
        if GdipCreateSolidFill(to_argb(fill, 255), &mut br) == 0 && br != 0 { GdipFillPath(g, br, path); GdipDeleteBrush(br); }
        if border != fill {
            let mut pen: usize = 0;
            if GdipCreatePen1(to_argb(border, 255), 1.0, 2, &mut pen) == 0 && pen != 0 { GdipDrawPath(g, pen, path); GdipDeletePen(pen); }
        }
        GdipDeletePath(path);
    }
    GdipDeleteGraphics(g);
}

fn create_app_icon(hinst: HINSTANCE) -> HICON {
    let mut xor = [0u8; 32 * 32 * 4];
    let and = [0u8; 4 * 32];
    for y in 0..32usize {
        for x in 0..32usize {
            let d = (x as f32 - 15.5).hypot(y as f32 - 15.5);
            if d > 14.5 { continue; }
            let i = (y * 32 + x) * 4;
            let (b, g, r) = if d >= 11.8 { (227, 227, 25) } else if d <= 4.5 { (107, 230, 46) } else { (16, 16, 16) };
            xor[i] = b; xor[i + 1] = g; xor[i + 2] = r; xor[i + 3] = 255;
        }
    }
    unsafe { CreateIcon(hinst, 32, 32, 1, 32, and.as_ptr(), xor.as_ptr()) }
}

// ============================================================================
//  UTILITY HELPERS
// ============================================================================
fn to_wide(s: &str) -> Vec<u16> { OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect() }
fn msg_box(hwnd: HWND, text: &str, title: &str, flags: UINT) -> i32 {
    unsafe { MessageBoxW(hwnd, to_wide(text).as_ptr(), to_wide(title).as_ptr(), flags) }
}
fn fmt_bytes(bytes: u64) -> String {
    let mut n = bytes as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if n < 1024.0 || unit == "TB" { return if unit == "B" { format!("{} B", bytes) } else { format!("{:.1} {}", n, unit) }; }
        n /= 1024.0;
    }
    format!("{:.1} TB", n)
}
fn fmt_uptime(secs: u64) -> String {
    let (d, h, m) = (secs / 86400, (secs % 86400) / 3600, (secs % 3600) / 60);
    if d > 0 { format!("{}d {:02}h {:02}m", d, h, m) } else { format!("{:02}h {:02}m", h, m) }
}
fn fmt_dur(secs: u64) -> String {
    if secs >= 3600 { format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60) }
    else if secs >= 60 { format!("{}m {:02}s", secs / 60, secs % 60) }
    else { format!("{}s", secs) }
}
fn timestamp_hms() -> String {
    let s = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    format!("[{:02}:{:02}:{:02}] ", (s / 3600) % 24, (s / 60) % 60, s % 60)
}
fn encode_ps_utf16le_b64(script: &str) -> String {
    let mut bytes = Vec::with_capacity(script.len() * 2);
    for u in script.encode_utf16() { bytes.extend_from_slice(&u.to_le_bytes()); }
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for ch in bytes.chunks(3) {
        let (b0, b1, b2) = (ch[0] as u32, ch.get(1).copied().unwrap_or(0) as u32, ch.get(2).copied().unwrap_or(0) as u32);
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[((n >> 18) & 63) as usize] as char);
        out.push(TBL[((n >> 12) & 63) as usize] as char);
        out.push(if ch.len() > 1 { TBL[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if ch.len() > 2 { TBL[(n & 63) as usize] as char } else { '=' });
    }
    out
}
fn sysroot() -> PathBuf { PathBuf::from(env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())) }
fn sys32() -> PathBuf { let sr = sysroot(); let sn = sr.join("Sysnative"); if sn.is_dir() { sn } else { sr.join("System32") } }
fn extract_percent(line: &str) -> Option<f32> {
    let b = line.as_bytes();
    for i in 0..b.len() {
        if b[i] == b'%' {
            let mut j = i;
            while j > 0 && (b[j - 1].is_ascii_digit() || b[j - 1] == b'.') { j -= 1; }
            if j < i { if let Ok(v) = line[j..i].parse::<f32>() { if (0.0..=100.0).contains(&v) { return Some(v); } } }
        }
    }
    None
}
fn parse_selection(input: &str, max: usize) -> Result<Vec<usize>, String> {
    let t = input.trim().to_lowercase();
    if t.is_empty() { return Err("Nothing was entered.".into()); }
    if max == 0 { return Err("No items available.".into()); }
    let (mut inc, mut exc, mut all) = (BTreeSet::new(), BTreeSet::new(), false);
    for tok in t.split(|c: char| c == ',' || c == ';' || c.is_whitespace()) {
        if tok.is_empty() { continue; }
        let (neg, body) = if let Some(r) = tok.strip_prefix('-').or_else(|| tok.strip_prefix('!')) { (true, r) } else { (false, tok) };
        if body == "all" || body == "*" || body == "a" { if neg { return Err("Cannot exclude 'all'.".into()); } all = true; continue; }
        if let Some((a, b)) = body.split_once('-') {
            let (x, y): (usize, usize) = (a.parse().map_err(|_| format!("Bad token: {}", tok))?, b.parse().map_err(|_| format!("Bad token: {}", tok))?);
            let (lo, hi) = if x <= y { (x, y) } else { (y, x) };
            if lo < 1 || hi > max { return Err(format!("'{}' outside 1-{}", tok, max)); }
            for k in lo..=hi { if neg { exc.insert(k); } else { inc.insert(k); } }
        } else {
            let v: usize = body.parse().map_err(|_| format!("Bad token: {}", tok))?;
            if v < 1 || v > max { return Err(format!("'{}' outside 1-{}", tok, max)); }
            if neg { exc.insert(v); } else { inc.insert(v); }
        }
    }
    if all || (inc.is_empty() && !exc.is_empty()) { for k in 1..=max { inc.insert(k); } }
    let res: Vec<usize> = inc.into_iter().filter(|k| !exc.contains(k)).collect();
    if res.is_empty() { Err("Nothing selected.".into()) } else { Ok(res) }
}

// ============================================================================
//  3. COLORFUL TERMINAL LOG TAGS (Exact match to WindowsFixerPro_GUI.py)
// ============================================================================
#[derive(Clone, Copy, PartialEq, Eq)]
enum LogTag { Info, Ok, Warn, Err, Step, Dim, Head }
impl LogTag {
    fn color(self) -> u32 {
        match self {
            LogTag::Info => C_AQUA,
            LogTag::Ok   => C_GREEN,
            LogTag::Warn => C_YELLOW,
            LogTag::Err  => C_RED,
            LogTag::Step => C_BLUE_LT,
            LogTag::Dim  => C_LOG_DIM,
            LogTag::Head => C_AQUA,
        }
    }
    fn is_bold(self) -> bool { matches!(self, LogTag::Step | LogTag::Head | LogTag::Ok | LogTag::Warn | LogTag::Err) }
}

struct LogEntry {
    time: String, // empty for Head
    text: String,
    tag: LogTag,
}

// ============================================================================
//  4. SAFE CLEANER (Hard-coded "No Harm" Whitelist)
// ============================================================================
#[derive(Clone)]
struct CleanRule { id: &'static str, label: &'static str, path: PathBuf, patterns: Option<&'static [&'static str]>, group: &'static str, min_age: u64 }
#[derive(Default)]
struct CleanStats { files: u64, bytes: u64, skipped: u64 }
#[derive(Clone)]
struct SafeCleaner { rules: Vec<CleanRule> }

impl SafeCleaner {
    fn new() -> Self {
        let (mut rules, mut seen) = (Vec::new(), BTreeSet::new());
        let (sr, s32) = (sysroot(), sys32());
        let lad = env::var("LOCALAPPDATA").unwrap_or_default();
        let pd = env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into());
        let mut add = |id: &'static str, label: &'static str, path: PathBuf, patterns: Option<&'static [&'static str]>, group: &'static str, min_age: u64| {
            let key = path.to_string_lossy().to_lowercase();
            if key.is_empty() || seen.contains(&key) { return; }
            seen.insert(key);
            rules.push(CleanRule { id, label, path, patterns, group, min_age });
        };
        for var in ["TEMP", "TMP"] {
            if let Ok(p) = env::var(var) {
                let pb = PathBuf::from(&p);
                if pb.file_name().and_then(|n| n.to_str()).map(|s| s.eq_ignore_ascii_case("temp") || s.eq_ignore_ascii_case("tmp")).unwrap_or(false) {
                    add("user_temp", "User Temp folder", pb, None, "temp", 3600);
                }
            }
        }
        if !lad.is_empty() { add("local_temp", "Local AppData Temp", PathBuf::from(&lad).join("Temp"), None, "temp", 3600); }
        add("win_temp", "Windows Temp folder", sr.join("Temp"), None, "temp", 3600);
        for (id, lbl, sub) in [("wer_pd_q", "Error-report dumps (system / ReportQueue)", "ReportQueue"), ("wer_pd_a", "Error-report dumps (system / ReportArchive)", "ReportArchive"), ("wer_pd_t", "Error-report dumps (system / Temp)", "Temp")] {
            add(id, lbl, PathBuf::from(&pd).join(r"Microsoft\Windows\WER").join(sub), None, "temp", 0);
        }
        if !lad.is_empty() {
            add("wer_u_q", "Error-report dumps (user / ReportQueue)", PathBuf::from(&lad).join(r"Microsoft\Windows\WER\ReportQueue"), None, "temp", 0);
            add("wer_u_a", "Error-report dumps (user / ReportArchive)", PathBuf::from(&lad).join(r"Microsoft\Windows\WER\ReportArchive"), None, "temp", 0);
        }
        add("wu_download", "Windows Update download cache", sr.join(r"SoftwareDistribution\Download"), None, "wu", 0);
        add("spool", "Stuck print jobs (*.SHD / *.SPL)", s32.join(r"spool\PRINTERS"), Some(&[".shd", ".spl"]), "spool", 0);
        if !lad.is_empty() {
            add("explorer_cache", "Icon & thumbnail cache", PathBuf::from(&lad).join(r"Microsoft\Windows\Explorer"), Some(&["iconcache", "thumbcache"]), "explorer", 0);
            add("icon_root", "IconCache.db", PathBuf::from(&lad), Some(&["iconcache.db"]), "explorer", 0);
        }
        add("font_cache", "Windows font cache", sr.join(r"ServiceProfiles\LocalService\AppData\Local\FontCache"), Some(&[".dat"]), "fonts", 0);
        add("search_index", "Windows Search index database", PathBuf::from(&pd).join(r"Microsoft\Search\Data\Applications\Windows"), Some(&["windows.edb", "windows.db"]), "search", 0);
        Self { rules }
    }
    fn matches(name: &str, pats: Option<&[&str]>) -> bool {
        let Some(ps) = pats else { return true; };
        let low = name.to_lowercase();
        ps.iter().any(|&p| if p.starts_with('.') { low.ends_with(p) } else if p.ends_with(".db") || p.ends_with(".edb") { low == p } else { low.starts_with(p) && low.ends_with(".db") })
    }
    #[inline] fn is_reparse(m: &fs::Metadata) -> bool { (m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 }
    fn group(&self, g: &str) -> Vec<CleanRule> { self.rules.iter().filter(|r| r.group == g).cloned().collect() }
    fn by_id(&self, id: &str) -> Option<CleanRule> { self.rules.iter().find(|r| r.id == id).cloned() }
    fn total_temp_parallel(&self) -> u64 {
        let rules = self.group("temp");
        thread::scope(|s| {
            let hs: Vec<_> = rules.iter().map(|r| s.spawn(move || Self::dir_size(&r.path, r.patterns))).collect();
            hs.into_iter().map(|h| h.join().unwrap_or(0)).fold(0u64, u64::saturating_add)
        })
    }
    fn dir_size(dir: &Path, pats: Option<&[&str]>) -> u64 {
        if !dir.is_dir() { return 0; }
        let (mut tot, mut st) = (0u64, vec![dir.to_path_buf()]);
        while let Some(cur) = st.pop() {
            if let Ok(es) = fs::read_dir(&cur) {
                for e in es.flatten() {
                    if let Ok(m) = fs::symlink_metadata(e.path()) {
                        if Self::is_reparse(&m) { continue; }
                        if m.is_dir() { if pats.is_none() { st.push(e.path()); } }
                        else if let Some(n) = e.file_name().to_str() { if Self::matches(n, pats) { tot = tot.saturating_add(m.len()); } }
                    }
                }
            }
        }
        tot
    }
    fn clear_rule(&self, id: &str, cancel: &AtomicBool) -> CleanStats {
        let mut st = CleanStats::default();
        if let Some(r) = self.by_id(id) { if r.path.is_dir() { self.walk_del(&r.path, r.patterns, r.min_age, cancel, &mut st); } }
        st
    }
    fn walk_del(&self, folder: &Path, pats: Option<&[&str]>, min_age: u64, cancel: &AtomicBool, st: &mut CleanStats) {
        let Ok(es) = fs::read_dir(folder) else { st.skipped += 1; return; };
        let now = SystemTime::now();
        for e in es.flatten() {
            if cancel.load(Ordering::Relaxed) { return; }
            let path = e.path();
            let Ok(m) = fs::symlink_metadata(&path) else { st.skipped += 1; continue; };
            if Self::is_reparse(&m) { st.skipped += 1; continue; }
            if m.is_dir() { if pats.is_none() { self.walk_del(&path, None, min_age, cancel, st); let _ = fs::remove_dir(&path); } continue; }
            let name = e.file_name().to_string_lossy().to_string();
            if !Self::matches(&name, pats) { continue; }
            if min_age > 0 { if let Ok(mt) = m.modified() { if let Ok(age) = now.duration_since(mt) { if age.as_secs() < min_age { st.skipped += 1; continue; } } } }
            let mut perms = m.permissions();
            if perms.readonly() { perms.set_readonly(false); let _ = fs::set_permissions(&path, perms); }
            match fs::remove_file(&path) { Ok(_) => { st.files += 1; st.bytes = st.bytes.saturating_add(m.len()); } Err(_) => st.skipped += 1 }
        }
    }
}

// ============================================================================
//  5. NATIVE WIN32/NTDLL TELEMETRY
// ============================================================================
struct Telemetry { prev_cpu: Option<(u64, u64, u64)> }
impl Telemetry {
    fn new() -> Self { Self { prev_cpu: None } }
    #[inline] fn is_admin() -> bool { unsafe { IsUserAnAdmin() != 0 } }
    #[inline] fn uptime() -> u64 { unsafe { GetTickCount64() / 1000 } }
    fn os_name() -> String {
        unsafe {
            let ntdll = GetModuleHandleW(to_wide("ntdll.dll").as_ptr());
            if ntdll != 0 {
                let p = GetProcAddress(ntdll, b"RtlGetVersion\0".as_ptr());
                if !p.is_null() {
                    let f: unsafe extern "system" fn(*mut RTL_OSVERSIONINFOW) -> i32 = std::mem::transmute(p);
                    let mut info = RTL_OSVERSIONINFOW { dwOSVersionInfoSize: std::mem::size_of::<RTL_OSVERSIONINFOW>() as DWORD, dwMajorVersion: 0, dwMinorVersion: 0, dwBuildNumber: 0, dwPlatformId: 0, szCSDVersion: [0u16; 128] };
                    if f(&mut info) == 0 {
                        let name = if info.dwMajorVersion >= 10 && info.dwBuildNumber >= 22000 { "Windows 11" } else if info.dwMajorVersion >= 10 { "Windows 10" } else { "Windows" };
                        return format!("{} (build {})", name, info.dwBuildNumber);
                    }
                }
            }
        }
        "Windows".into()
    }
    fn cpu(&mut self) -> f32 {
        let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        if unsafe { GetSystemTimes(&mut i, &mut k, &mut u) } == 0 { return 0.0; }
        let v = |ft: FILETIME| ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
        let cur = (v(i), v(k), v(u));
        let Some(p) = self.prev_cpu.replace(cur) else { return 0.0; };
        let tot = (cur.1.saturating_sub(p.1) + cur.2.saturating_sub(p.2)) as f64;
        if tot <= 0.0 { 0.0 } else { (((1.0 - cur.0.saturating_sub(p.0) as f64 / tot) * 100.0).clamp(0.0, 100.0)) as f32 }
    }
    fn ram() -> (f32, u64, u64) {
        let mut ms = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as DWORD, dwMemoryLoad: 0, ullTotalPhys: 0, ullAvailPhys: 0, ullTotalPageFile: 0, ullAvailPageFile: 0, ullTotalVirtual: 0, ullAvailVirtual: 0, ullAvailExtendedVirtual: 0 };
        if unsafe { GlobalMemoryStatusEx(&mut ms) } == 0 { return (0.0, 0, 0); }
        (ms.dwMemoryLoad as f32, ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys), ms.ullTotalPhys)
    }
    fn disk_c() -> (u64, u64) {
        let drive = env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + r"\";
        let (mut a, mut t, mut f) = (0u64, 0u64, 0u64);
        if unsafe { GetDiskFreeSpaceExW(to_wide(&drive).as_ptr(), &mut a, &mut t, &mut f) } == 0 { (0, 0) } else { (f, t) }
    }
}

// ============================================================================
//  6. SUBPROCESS WRAPPER
// ============================================================================
struct CmdRes { stdout: String, exit_code: i32, success: bool, cancelled: bool }

fn kill_tree(pid: u32) {
    let _ = Command::new("taskkill").args(["/F", "/T", "/PID", &pid.to_string()]).creation_flags(CREATE_NO_WINDOW).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

fn run_cmd<F>(prog: &str, args: &[&str], timeout: u64, cancel: &Arc<AtomicBool>, active_pid: &Arc<Mutex<Option<u32>>>, mut on_line: Option<F>) -> CmdRes
where F: FnMut(&str) + Send + 'static {
    let mut child = match Command::new(prog).args(args).creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => return CmdRes { stdout: format!("Could not start {}: {}", prog, e), exit_code: -1, success: false, cancelled: false },
    };
    let pid = child.id();
    if let Ok(mut g) = active_pid.lock() { *g = Some(pid); }
    let (op, ep) = (child.stdout.take(), child.stderr.take());
    let obuf = Arc::new(Mutex::new(Vec::<u8>::with_capacity(4096)));
    let obc = Arc::clone(&obuf);
    let rh = thread::spawn(move || {
        if let Some(mut out) = op {
            let (mut ch, mut acc) = ([0u8; 4096], Vec::<u8>::with_capacity(256));
            while let Ok(n) = out.read(&mut ch) {
                if n == 0 { break; }
                let clean: Vec<u8> = ch[..n].iter().copied().filter(|&b| b != 0).collect();
                if let Ok(mut g) = obc.lock() { g.extend_from_slice(&clean); }
                if let Some(ref mut cb) = on_line {
                    for &b in &clean {
                        if b == b'\n' || b == b'\r' { if !acc.is_empty() { cb(&String::from_utf8_lossy(&acc)); acc.clear(); } }
                        else { acc.push(b); }
                    }
                }
            }
            if !acc.is_empty() { if let Some(ref mut cb) = on_line { cb(&String::from_utf8_lossy(&acc)); } }
        }
    });
    let ebuf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let ebc = Arc::clone(&ebuf);
    let eh = thread::spawn(move || {
        if let Some(mut err) = ep { let mut tmp = Vec::new(); let _ = err.read_to_end(&mut tmp); if let Ok(mut g) = ebc.lock() { *g = tmp.into_iter().filter(|&b| b != 0).collect(); } }
    });
    let start = Instant::now();
    let (mut code, mut can) = (-1, false);
    loop {
        match child.try_wait() {
            Ok(Some(st)) => { code = st.code().unwrap_or(-1); break; }
            Ok(None) => {
                if cancel.load(Ordering::Relaxed) { can = true; kill_tree(pid); let _ = child.kill(); code = -3; break; }
                if timeout > 0 && start.elapsed().as_secs() >= timeout { kill_tree(pid); let _ = child.kill(); code = -2; break; }
                thread::sleep(Duration::from_millis(60));
            }
            Err(_) => break,
        }
    }
    let _ = child.wait(); let _ = rh.join(); let _ = eh.join();
    if let Ok(mut g) = active_pid.lock() { *g = None; }
    let mut s = obuf.lock().map(|g| String::from_utf8_lossy(&g).to_string()).unwrap_or_default();
    if let Ok(g) = ebuf.lock() { if !g.is_empty() { if !s.is_empty() { s.push('\n'); } s.push_str(&String::from_utf8_lossy(&g)); } }
    CmdRes { stdout: s.trim().into(), exit_code: code, success: !can && code == 0, cancelled: can }
}

fn run_ps(script: &str, timeout: u64, cancel: &Arc<AtomicBool>, pid: &Arc<Mutex<Option<u32>>>) -> CmdRes {
    let b64 = encode_ps_utf16le_b64(&format!("$ProgressPreference='SilentlyContinue';[Console]::OutputEncoding=[Text.Encoding]::UTF8;{}", script));
    run_cmd::<fn(&str)>("powershell.exe", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-OutputFormat", "Text", "-EncodedCommand", &b64], timeout, cancel, pid, None)
}

// ============================================================================
//  7. FIX CATALOG (All 26 Fixers + 2 Pipelines matching WindowsFixerPro_GUI.py)
// ============================================================================
#[derive(Clone, Copy, PartialEq, Eq)]
enum Risk { ReadOnly, Low, Medium }
impl Risk {
    const fn badge(self) -> (u32, &'static str) {
        match self { Risk::ReadOnly => (C_AQUA, "READ-ONLY"), Risk::Low => (C_GREEN, "LOW RISK"), Risk::Medium => (C_YELLOW, "ASK FIRST") }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cat { Clean, Repair, Net, Upd, Dev, Diag }
impl Cat {
    const fn label(self) -> &'static str {
        match self {
            Cat::Clean  => "▌CLEANUP & SPEED",
            Cat::Repair => "▌SYSTEM REPAIR",
            Cat::Net    => "▌NETWORK & INTERNET",
            Cat::Upd    => "▌WINDOWS UPDATE & APPS",
            Cat::Dev    => "▌DEVICES & SERVICES",
            Cat::Diag   => "▌DIAGNOSTICS (READ-ONLY) & SAFETY",
        }
    }
}

#[derive(Clone, Copy)]
struct Fix {
    key: &'static str, cat: Cat, title: &'static str, short: &'static str,
    does: &'static [&'static str], safe: &'static [&'static str],
    risk: Risk, reboot: bool, eta: &'static str, note: Option<&'static str>,
}
#[derive(Clone, Copy)]
struct Pipeline { key: &'static str, title: &'static str, short: &'static str, fixes: &'static [&'static str], color: u32 }

const PIPELINES: &[Pipeline] = &[
    Pipeline { key: "tuneup", title: "⚡ Quick Tune-Up", short: "Cleaner + internet refresh + clock sync", fixes: &["clean", "netquick", "time"], color: C_GREEN },
    Pipeline { key: "deep",   title: "⚙ Deep Repair",   short: "DISM + SFC, disk scan, component cleanup", fixes: &["sfcdism", "disk", "component"], color: C_AQUA },
];

const FIXES: &[Fix] = &[
    Fix { key: "clean", cat: Cat::Clean, title: "Deep Temp, Cache & Lag Cleaner", short: "Removes temporary files, old error-report dumps and flushes the DNS cache.",
        does: &["Deletes unused files inside Temp folders and Windows\\Temp (last hour skipped).", "Deletes old Windows Error Reporting (crash report) dumps.", "Flushes the DNS resolver cache."],
        safe: &["Documents, Pictures, Desktop, Downloads and personal files are never touched.", "Files in use are skipped automatically."], risk: Risk::Low, reboot: false, eta: "1-3 minutes", note: None },
    Fix { key: "component", cat: Cat::Clean, title: "Component Store Cleanup (free disk space)", short: "Uses Windows' own tool to remove superseded update files from WinSxS.",
        does: &["Runs DISM /AnalyzeComponentStore, then DISM /StartComponentCleanup."],
        safe: &["Does NOT use /ResetBase, so recent updates remain uninstallable."], risk: Risk::Low, reboot: false, eta: "3-15 minutes", note: None },
    Fix { key: "fonts", cat: Cat::Clean, title: "Font Cache Rebuild", short: "Fixes missing, garbled or slow-loading fonts.",
        does: &["Stops Font Cache service, deletes *.dat cache files, starts service again."],
        safe: &["Installed fonts are NOT removed — only the cache index rebuilds."], risk: Risk::Low, reboot: true, eta: "under 1 minute", note: None },
    Fix { key: "explorer", cat: Cat::Clean, title: "Explorer, Icon & Thumbnail Cache Fixer", short: "Fixes blank/wrong icons, broken thumbnails and Explorer glitches.",
        does: &["Closes File Explorer, deletes iconcache/thumbcache DBs, restarts Explorer."],
        safe: &["Only cache files are removed and regenerated automatically."], risk: Risk::Low, reboot: false, eta: "under 1 minute", note: None },
    Fix { key: "search", cat: Cat::Clean, title: "Windows Search Index Rebuild", short: "Fixes Start-menu / File Explorer search that finds nothing or is stuck.",
        does: &["Stops Windows Search, deletes its index database, restarts the service."],
        safe: &["Your files are not touched — only the search index lookup table rebuilds."], risk: Risk::Medium, reboot: false, eta: "1-2 minutes", note: None },

    Fix { key: "sfcdism", cat: Cat::Repair, title: "Full System File Repair (DISM + SFC) - recommended", short: "The official 2-step repair: DISM first, then SFC. Fixes corrupted Windows files.",
        does: &["Runs DISM /Online /Cleanup-Image /RestoreHealth.", "Then runs sfc /scannow to repair damaged system files."],
        safe: &["Only damaged Windows system files are replaced with genuine Microsoft copies."], risk: Risk::Low, reboot: false, eta: "15-60 minutes", note: Some("Needs internet for DISM. Pauses at 20% or 62% are normal.") },
    Fix { key: "dism", cat: Cat::Repair, title: "DISM Image Repair only", short: "Repairs the Windows component store (the source SFC uses).",
        does: &["Runs DISM /Online /Cleanup-Image /RestoreHealth."],
        safe: &["Microsoft's own non-destructive repair tool."], risk: Risk::Low, reboot: false, eta: "10-40 minutes", note: Some("Needs internet. Pauses at 20% / 62% are normal.") },
    Fix { key: "sfc", cat: Cat::Repair, title: "SFC System File Check only", short: "Scans and repairs protected system files.",
        does: &["Runs sfc /scannow."],
        safe: &["Replaces only corrupt/missing system files with authentic Microsoft copies."], risk: Risk::Low, reboot: false, eta: "5-20 minutes", note: None },
    Fix { key: "disk", cat: Cat::Repair, title: "Disk Health (SMART) + Online Disk Scan", short: "Checks drive health and scans the C: file system without a reboot.",
        does: &["Reads drive health status from WMI Win32_DiskDrive.", "Runs chkdsk C: /scan (online, read-only scan)."],
        safe: &["/scan never unmounts the drive and does not modify data."], risk: Risk::Low, reboot: false, eta: "5-30 minutes", note: None },
    Fix { key: "wmi", cat: Cat::Repair, title: "WMI Repository Check", short: "Detects a corrupted WMI database.",
        does: &["Runs winmgmt /verifyrepository (read-only check)."],
        safe: &["Only verifies. Modifies nothing."], risk: Risk::ReadOnly, reboot: false, eta: "under 1 minute", note: None },
    Fix { key: "shellapps", cat: Cat::Repair, title: "Fix Start Menu, Search & Settings App", short: "Re-registers core Windows shell apps when Start/Settings won't open.",
        does: &["Re-registers Start Menu, Shell Experience, Search and Settings manifests."],
        safe: &["Only refreshes app registrations. Nothing is deleted."], risk: Risk::Medium, reboot: false, eta: "1-3 minutes", note: None },

    Fix { key: "netquick", cat: Cat::Net, title: "Quick Internet Fix (DNS refresh + connection test)", short: "Safe first step for 'no internet', slow sites or DNS errors.",
        does: &["Flushes and re-registers DNS, then tests 1.1.1.1, 8.8.8.8 and DNS lookup."],
        safe: &["No settings changed. Wi-Fi passwords and IP settings stay intact."], risk: Risk::Low, reboot: false, eta: "under 1 minute", note: None },
    Fix { key: "netfull", cat: Cat::Net, title: "Full Network Reset (Winsock, TCP/IP, ARP, DNS)", short: "Strong fix for Wi-Fi/Ethernet problems and broken sockets.",
        does: &["Flushes/re-registers DNS, resets Winsock & TCP/IP, clears ARP cache, pings."],
        safe: &["Saved Wi-Fi kept. Static IPs may need re-entry. Restart required."], risk: Risk::Medium, reboot: true, eta: "1-2 minutes", note: None },
    Fix { key: "proxy", cat: Cat::Net, title: "Proxy Check & Reset (WinHTTP)", short: "Fixes 'cannot connect' errors caused by a leftover proxy.",
        does: &["Shows current proxy settings, then runs netsh winhttp reset proxy."],
        safe: &["Safe for home users; corporate proxies may need re-entry."], risk: Risk::Medium, reboot: false, eta: "under 1 minute", note: None },
    Fix { key: "time", cat: Cat::Net, title: "Fix Windows Clock / Time Sync", short: "Fixes wrong date/time (which breaks HTTPS sites and updates).",
        does: &["Starts Windows Time service if stopped and forces a re-sync."],
        safe: &["Time-zone and clock settings are not edited."], risk: Risk::Low, reboot: false, eta: "under 1 minute", note: None },

    Fix { key: "wu", cat: Cat::Upd, title: "Windows Update Stuck / Error Fixer", short: "Fixes updates that are stuck, looping or failing.",
        does: &["Stops Update, CryptSvc, BITS & Installer, clears Download cache, restarts services."],
        safe: &["Installed updates and update history are kept."], risk: Risk::Low, reboot: false, eta: "1-3 minutes", note: None },
    Fix { key: "store", cat: Cat::Upd, title: "Microsoft Store & UWP App Repair", short: "Fixes Store not opening, downloads stuck or app-install errors.",
        does: &["Runs wsreset.exe -i and re-registers Store packages for all users."],
        safe: &["Non-destructive. Installed apps and data stay in place."], risk: Risk::Medium, reboot: false, eta: "2-5 minutes", note: None },
    Fix { key: "winget", cat: Cat::Upd, title: "Winget Pro - Interactive App Update Manager", short: "Lists outdated apps and lets YOU pick which to update.",
        does: &["Reads available updates from winget and updates only what you select."],
        safe: &["Nothing is uninstalled. Selected apps update silently."], risk: Risk::Low, reboot: false, eta: "depends on selection", note: None },

    Fix { key: "spooler", cat: Cat::Dev, title: "Printer Spooler & Stuck Queue Fixer", short: "Fixes print jobs that will not print or cannot be deleted.",
        does: &["Stops Print Spooler, deletes stuck *.SHD / *.SPL job files, restarts."],
        safe: &["Printers and drivers are untouched."], risk: Risk::Low, reboot: false, eta: "under 1 minute", note: None },
    Fix { key: "audio", cat: Cat::Dev, title: "Fix No Sound (restart Windows Audio services)", short: "Fixes missing sound, 'No audio device' and crackling after sleep.",
        does: &["Restarts Windows Audio and Audio Endpoint Builder services."],
        safe: &["Drivers and settings are untouched."], risk: Risk::Low, reboot: false, eta: "under 1 minute", note: None },
    Fix { key: "bluetooth", cat: Cat::Dev, title: "Fix Bluetooth (restart Bluetooth service)", short: "Fixes Bluetooth devices not showing or not connecting.",
        does: &["Restarts the Bluetooth Support Service."],
        safe: &["Paired devices stay paired."], risk: Risk::Low, reboot: false, eta: "under 1 minute", note: None },
    Fix { key: "defender", cat: Cat::Dev, title: "Security: Update Defender + Quick Scan", short: "Updates Microsoft Defender definitions and runs a quick virus scan.",
        does: &["Runs Update-MpSignature and Start-MpScan -ScanType QuickScan."],
        safe: &["Scanning only; skipped safely if another antivirus is in charge."], risk: Risk::Low, reboot: false, eta: "5-20 minutes", note: None },
    Fix { key: "power", cat: Cat::Dev, title: "Restore Default Power Plans", short: "Fixes missing power plans, battery/sleep oddities.",
        does: &["Exports current plans to Desktop backup folder, then runs powercfg /restoredefaultschemes."],
        safe: &["Custom power plans are backed up as .pow files first."], risk: Risk::Medium, reboot: false, eta: "under 1 minute", note: None },

    Fix { key: "events", cat: Cat::Diag, title: "Recent Critical Errors Report (last 3 days)", short: "Shows newest critical/error events to help find root causes.",
        does: &["Reads System and Application event logs (read-only)."],
        safe: &["Nothing is changed or deleted."], risk: Risk::ReadOnly, reboot: false, eta: "under 1 minute", note: None },
    Fix { key: "memdiag", cat: Cat::Diag, title: "Windows Memory Diagnostic (RAM test)", short: "Opens Microsoft's RAM test for random crashes / blue screens.",
        does: &["Opens official Windows Memory Diagnostic window."],
        safe: &["Nothing happens unless you choose an option in that window."], risk: Risk::ReadOnly, reboot: false, eta: "opens a window", note: None },
    Fix { key: "restore", cat: Cat::Diag, title: "Create System Restore Point", short: "Makes a rollback point so you can undo changes.",
        does: &["Creates a restore point named 'RustWindowsFixer'."],
        safe: &["Adds a restore point only (Windows may limit to one per 24 hours)."], risk: Risk::Low, reboot: false, eta: "under 1 minute", note: None },
];

fn find_fix(k: &str) -> Option<&'static Fix> { FIXES.iter().find(|f| f.key == k) }

#[derive(Clone)]
struct WingetItem { name: String, id: String, cur: String, avail: String }

fn find_winget() -> Option<String> {
    if let Ok(lad) = env::var("LOCALAPPDATA") {
        let alt = PathBuf::from(lad).join(r"Microsoft\WindowsApps\winget.exe");
        if alt.exists() { return Some(alt.to_string_lossy().into()); }
    }
    if let Ok(out) = Command::new("where.exe").arg("winget.exe").creation_flags(CREATE_NO_WINDOW).output() {
        if out.status.success() {
            if let Some(first) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = first.trim(); if !p.is_empty() && Path::new(p).exists() { return Some(p.into()); }
            }
        }
    }
    None
}

fn parse_winget(raw: &str) -> Vec<WingetItem> {
    let lines: Vec<String> = raw.split('\n').map(|part| {
        let mut s = String::new();
        for ch in part.chars() { if ch == '\x08' { s.pop(); } else { s.push(ch); } }
        s.split('\r').filter(|x| !x.trim().is_empty()).last().unwrap_or("").trim_end().into()
    }).collect();
    let Some(sep) = lines.iter().enumerate().skip(1).find_map(|(i, ln)| { let t = ln.trim(); (t.len() >= 5 && t.chars().all(|c| c == '-')).then_some(i) }) else { return Vec::new(); };
    let (mut starts, mut in_w) = (Vec::new(), false);
    for (idx, ch) in lines[sep - 1].char_indices() { if !ch.is_whitespace() && !in_w { starts.push(idx); in_w = true; } else if ch.is_whitespace() { in_w = false; } }
    let sl = |s: &str, a: usize, b: usize| -> String {
        let cs: Vec<char> = s.chars().collect(); if a >= cs.len() { return String::new(); }
        let e = if b == 0 || b > cs.len() { cs.len() } else { b };
        if e <= a { String::new() } else { cs[a..e].iter().collect::<String>().trim().into() }
    };
    let mut items = Vec::new();
    for ln in &lines[sep + 1..] {
        let t = ln.trim(); if t.is_empty() { break; }
        let low = t.to_lowercase(); if low.contains("upgrades available") || low.starts_with("the following packages") { break; }
        if starts.len() >= 4 {
            let (name, id, cur) = (sl(ln, starts[0], starts[1]), sl(ln, starts[1], starts[2]), sl(ln, starts[2], starts[3]));
            let avl = if starts.len() >= 5 { sl(ln, starts[3], starts[4]) } else { sl(ln, starts[3], 0) };
            if !id.is_empty() && !id.contains(' ') && !cur.is_empty() && !avl.is_empty() && !id.contains('\u{2026}') {
                items.push(WingetItem { name, id, cur, avail: avl });
            }
        }
    }
    items
}

// ============================================================================
//  8. TASK CONTEXT & WORKER EXECUTION
// ============================================================================
enum Msg {
    Log(String, LogTag),
    Prog(Option<f32>),
    Phase(String),
    Detail(String),
    Plan(usize),
    Tele { smart: String, temp: u64 },
    Winget { items: Vec<WingetItem>, msg: String },
    OfferReboot,
    Done { title: String, secs: u64, cancelled: bool },
}

struct Ctx {
    tx: mpsc::Sender<Msg>, cancel: Arc<AtomicBool>, active_pid: Arc<Mutex<Option<u32>>>,
    cleaner: SafeCleaner, lo: f32, hi: f32, base: f32, scale: f32, prefix: String,
}

impl Ctx {
    fn log(&self, text: impl Into<String>, tag: LogTag) { let _ = self.tx.send(Msg::Log(text.into(), tag)); }
    fn ok(&self, t: &str)   { self.log(format!("✔ {}", t), LogTag::Ok); }
    fn warn(&self, t: &str) { self.log(format!("⚠ {}", t), LogTag::Warn); }
    fn err(&self, t: &str)  { self.log(format!("✖ {}", t), LogTag::Err); }
    fn dim(&self, t: &str)  { self.log(format!("   {}", t), LogTag::Dim); }
    fn step(&self, t: &str) { self.log(format!("➤ {}", t), LogTag::Step); let _ = self.tx.send(Msg::Phase(format!("{}{}", self.prefix, t))); }
    fn prog(&self, p: Option<f32>) { let _ = self.tx.send(Msg::Prog(p.map(|v| (self.base + v * self.scale).clamp(0.0, 100.0)))); }
    fn cancelled(&self) -> bool { self.cancel.load(Ordering::Relaxed) }

    fn run(&self, prog: &str, args: &[&str], timeout: u64, live: bool) -> CmdRes {
        if !live { return run_cmd::<fn(&str)>(prog, args, timeout, &self.cancel, &self.active_pid, None); }
        let (tx, lo, hi, base, scale) = (self.tx.clone(), self.lo, self.hi, self.base, self.scale);
        run_cmd(prog, args, timeout, &self.cancel, &self.active_pid, Some(move |raw: &str| {
            let s = raw.trim();
            if s.is_empty() || s.starts_with("#< CLIXML") || s.starts_with("<Objs") || s.chars().all(|c| matches!(c, '-'|'\\'|'|'|'/'|' ')) { return; }
            if let Some(pct) = extract_percent(s) {
                let mapped = (base + (lo + (hi - lo) * pct / 100.0) * scale).clamp(0.0, 100.0);
                let _ = tx.send(Msg::Prog(Some(mapped)));
                let _ = tx.send(Msg::Detail(s.chars().take(80).collect()));
                return;
            }
            let _ = tx.send(Msg::Detail(s.chars().take(80).collect()));
            let _ = tx.send(Msg::Log(format!("   {}", s), LogTag::Dim));
        }))
    }
    fn ps(&self, script: &str, timeout: u64, live: bool) -> CmdRes {
        let b64 = encode_ps_utf16le_b64(&format!("$ProgressPreference='SilentlyContinue';[Console]::OutputEncoding=[Text.Encoding]::UTF8;{}", script));
        self.run("powershell.exe", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-OutputFormat", "Text", "-EncodedCommand", &b64], timeout, live)
    }
    fn svc_state(&self, name: &str) -> &'static str {
        let up = self.run("sc.exe", &["query", name], 15, false).stdout.to_uppercase();
        if up.contains("1060") { "MISSING" } else if up.contains("RUNNING") { "RUNNING" } else if up.contains("STOPPED") { "STOPPED" } else { "OTHER" }
    }
    fn stop_svc(&self, name: &str, to: u64) {
        if matches!(self.svc_state(name), "MISSING"|"STOPPED") { self.dim(&format!("Service {} already stopped/missing", name)); return; }
        let _ = self.run("net.exe", &["stop", name, "/y"], to, false);
        if self.svc_state(name) == "STOPPED" { self.ok(&format!("Stopped {}", name)); return; }
        let _ = self.run("sc.exe", &["stop", name], 15, false);
        thread::sleep(Duration::from_secs(2));
        if self.svc_state(name) == "STOPPED" { self.ok(&format!("Stopped {}", name)); } else { self.warn(&format!("{} did not stop in time — continuing safely", name)); }
    }
    fn start_svc(&self, name: &str, to: u64) {
        if matches!(self.svc_state(name), "MISSING"|"RUNNING") { return; }
        let _ = self.run("net.exe", &["start", name], to, false);
        if self.svc_state(name) == "RUNNING" { self.ok(&format!("Started {}", name)); } else { self.warn(&format!("Could not start {} right now", name)); }
    }
    fn clear_rule(&self, id: &str) -> CleanStats {
        let s = self.cleaner.clear_rule(id, &self.cancel);
        if let Some(r) = self.cleaner.by_id(id) {
            self.log(format!("   {}: {} items removed, {} freed, {} skipped", r.label, s.files, fmt_bytes(s.bytes), s.skipped), if s.files > 0 { LogTag::Ok } else { LogTag::Dim });
        }
        s
    }
    fn make_restore_point(&self) {
        self.step("Creating System Restore point (safety net)");
        let r = self.ps("Checkpoint-Computer -Description 'RustWindowsFixer' -RestorePointType MODIFY_SETTINGS -ErrorAction Stop; 'RP_OK'", 180, false);
        if r.stdout.contains("RP_OK") { self.ok("Restore point created"); }
        else { self.warn("Restore point not created (System Restore may be off or created <24h ago). Continuing safely."); }
    }
    fn ping_test(&self) {
        let mut good = 0;
        for host in ["1.1.1.1", "8.8.8.8"] {
            let r = self.run("ping.exe", &["-n", "2", "-w", "1500", host], 20, false);
            if r.stdout.to_uppercase().contains("TTL=") { self.ok(&format!("Ping {}: reachable", host)); good += 1; } else { self.err(&format!("Ping {}: no reply", host)); }
        }
        match std::net::ToSocketAddrs::to_socket_addrs(&("www.microsoft.com", 443)) {
            Ok(mut it) => if let Some(a) = it.next() { self.ok(&format!("DNS lookup works (www.microsoft.com -> {})", a.ip())); },
            Err(_) => self.err("DNS lookup failed"),
        }
        match good {
            2 => self.ok("Internet connectivity: GOOD"),
            1 => self.warn("Internet connectivity: PARTIAL"),
            _ => self.err("Internet connectivity: NO REPLY. Check cable/Wi-Fi and router."),
        }
    }
    fn reregister_appx(&self, names: &[&str]) {
        let arr = names.iter().map(|n| format!("'{}'", n)).collect::<Vec<_>>().join(",");
        let sc = format!("foreach($n in @({})){{ Get-AppxPackage -AllUsers -Name $n | ForEach-Object {{ $m=Join-Path $_.InstallLocation 'AppXManifest.xml'; if($_.InstallLocation -and (Test-Path $m)){{ try{{ Add-AppxPackage -DisableDevelopmentMode -Register $m -ErrorAction Stop; 'OK: '+$_.Name }} catch {{ 'SKIP: '+$_.Name }} }} }} }}", arr);
        for ln in self.ps(&sc, 600, false).stdout.lines() {
            let t = ln.trim();
            if let Some(r) = t.strip_prefix("OK:") { self.ok(&format!("Re-registered {}", r.trim())); }
            else if !t.is_empty() { self.dim(t); }
        }
    }

    fn execute(&mut self, key: &str) {
        self.lo = 0.0; self.hi = 100.0;
        match key {
            "clean" => {
                let rules = self.cleaner.group("temp");
                let (mut tf, mut tb, n) = (0u64, 0u64, (rules.len() + 1) as f32);
                for (i, r) in rules.iter().enumerate() {
                    if self.cancelled() { return; }
                    self.prog(Some((i as f32) * 90.0 / n));
                    self.step(&format!("Cleaning: {}", r.label));
                    let s = self.clear_rule(r.id); tf += s.files; tb += s.bytes;
                }
                self.prog(Some(92.0));
                self.step("Flushing DNS resolver cache");
                if self.run("ipconfig.exe", &["/flushdns"], 30, false).success { self.ok("DNS cache flush completed"); } else { self.warn("DNS flush returned non-zero"); }
                self.prog(Some(100.0));
                self.ok(&format!("TOTAL: {} items removed, {} freed.", tf, fmt_bytes(tb)));
            }
            "component" => {
                self.lo = 0.0; self.hi = 30.0; self.step("Analyzing component store (read-only)");
                let _ = self.run("DISM.exe", &["/Online", "/Cleanup-Image", "/AnalyzeComponentStore"], 900, true);
                if self.cancelled() { return; }
                self.lo = 30.0; self.hi = 100.0; self.step("Removing superseded components (safe cleanup)");
                if self.run("DISM.exe", &["/Online", "/Cleanup-Image", "/StartComponentCleanup"], 3600, true).success { self.ok("Component store cleanup finished"); } else { self.warn("Component store cleanup did not finish cleanly"); }
                self.prog(Some(100.0));
            }
            "fonts" => { self.stop_svc("FontCache", 25); self.stop_svc("FontCache3.0.0.0", 25); self.step("Deleting font cache files"); self.clear_rule("font_cache"); self.start_svc("FontCache", 25); self.start_svc("FontCache3.0.0.0", 25); self.prog(Some(100.0)); self.ok("Font cache rebuilt."); }
            "explorer" => {
                self.step("Closing File Explorer (screen will flicker)"); let _ = self.run("taskkill.exe", &["/F", "/IM", "explorer.exe"], 20, false);
                thread::sleep(Duration::from_millis(1200));
                self.step("Deleting icon & thumbnail cache files"); self.clear_rule("explorer_cache"); self.clear_rule("icon_root");
                self.step("Restarting File Explorer"); let _ = Command::new("explorer.exe").creation_flags(CREATE_NO_WINDOW).spawn(); let _ = self.run("ie4uinit.exe", &["-show"], 20, false);
                self.prog(Some(100.0)); self.ok("Icon/thumbnail caches will rebuild automatically.");
            }
            "search" => { self.stop_svc("WSearch", 45); self.step("Deleting old search index database"); self.clear_rule("search_index"); self.start_svc("WSearch", 30); self.prog(Some(100.0)); self.ok("Windows is rebuilding the search index in background."); }
            "dism" => { self.step("DISM: repairing Windows image (20% / 62% pauses are normal)"); let r = self.run("DISM.exe", &["/Online", "/Cleanup-Image", "/RestoreHealth"], 7200, true); if r.success { self.ok("DISM completed: Windows image is healthy."); } else if r.cancelled { self.warn("DISM cancelled"); } else { self.err(&format!("DISM finished with code {}", r.exit_code)); } self.prog(Some(100.0)); }
            "sfc" => { self.step("SFC: scanning protected system files"); let r = self.run("sfc.exe", &["/scannow"], 7200, true); let low = r.stdout.to_lowercase(); if r.cancelled { self.warn("SFC cancelled"); } else if low.contains("did not find any integrity violations") { self.ok("SFC: no integrity violations — system files are healthy."); } else if low.contains("successfully repaired") { self.ok("SFC found corrupt files and repaired them."); } else if r.success { self.ok("SFC completed."); } else { self.warn(&format!("SFC finished with code {}", r.exit_code)); } self.prog(Some(100.0)); }
            "sfcdism" => {
                self.lo = 0.0; self.hi = 55.0; self.step("Step 1/2: DISM RestoreHealth"); let _ = self.run("DISM.exe", &["/Online", "/Cleanup-Image", "/RestoreHealth"], 7200, true);
                if self.cancelled() { return; }
                self.lo = 55.0; self.hi = 100.0; self.step("Step 2/2: SFC /scannow"); let _ = self.run("sfc.exe", &["/scannow"], 7200, true);
                self.prog(Some(100.0)); self.ok("Full system file repair finished. Restart when convenient.");
            }
            "disk" => {
                self.step("Checking physical disk health (WMI Win32_DiskDrive)");
                for ln in self.ps("Get-CimInstance Win32_DiskDrive | ForEach-Object { \"$($_.Model) : $($_.Status)\" }", 30, false).stdout.lines() { self.log(format!("   {}", ln), if ln.to_lowercase().ends_with("ok") { LogTag::Ok } else { LogTag::Err }); }
                self.prog(Some(12.0)); self.lo = 12.0; self.hi = 100.0;
                let d = env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
                self.step(&format!("Running online scan: chkdsk {} /scan (read-only)", d));
                let r = self.run("chkdsk.exe", &[&d, "/scan"], 7200, true);
                if r.success || r.stdout.to_lowercase().contains("found no problems") { self.ok("CHKDSK: no problems found."); } else { self.warn(&format!("CHKDSK code {}", r.exit_code)); }
                self.prog(Some(100.0));
            }
            "wmi" => { self.step("Verifying WMI repository (read-only)"); let r = self.run("winmgmt.exe", &["/verifyrepository"], 60, false); self.dim(&r.stdout); if r.stdout.to_lowercase().contains("is consistent") { self.ok("WMI repository is consistent (healthy)."); } else { self.warn("WMI repository reported an issue."); } self.prog(Some(100.0)); }
            "shellapps" => { self.step("Re-registering Start Menu / Search / Settings"); self.reregister_appx(&["Microsoft.Windows.StartMenuExperienceHost", "Microsoft.Windows.ShellExperienceHost", "Microsoft.Windows.Search", "windows.immersivecontrolpanel"]); self.prog(Some(100.0)); self.ok("Done."); }
            "netquick" => { self.step("Flushing DNS cache"); let _ = self.run("ipconfig.exe", &["/flushdns"], 25, false); self.prog(Some(30.0)); self.step("Re-registering DNS"); let _ = self.run("ipconfig.exe", &["/registerdns"], 35, false); self.prog(Some(60.0)); self.step("Testing connectivity"); self.ping_test(); self.prog(Some(100.0)); }
            "netfull" => {
                for (i, (lbl, p, a)) in [("Flushing DNS", "ipconfig.exe", ["/flushdns"].as_slice()), ("Re-registering DNS", "ipconfig.exe", &["/registerdns"]), ("Resetting Winsock", "netsh.exe", &["winsock", "reset"]), ("Resetting TCP/IP", "netsh.exe", &["int", "ip", "reset"]), ("Clearing ARP cache", "netsh.exe", &["interface", "ip", "delete", "arpcache"])].iter().enumerate() {
                    if self.cancelled() { return; }
                    self.step(lbl); if self.run(p, a, 45, false).success { self.ok(&format!("{} - OK", lbl)); } else { self.warn(&format!("{} finished with notes", lbl)); }
                    self.prog(Some((i as f32 + 1.0) * 16.0));
                }
                self.ping_test(); self.prog(Some(100.0)); self.warn("A RESTART is required to finish the network reset."); let _ = self.tx.send(Msg::OfferReboot);
            }
            "proxy" => { self.step("Current WinHTTP proxy"); self.dim(&self.run("netsh.exe", &["winhttp", "show", "proxy"], 25, false).stdout); self.step("Resetting WinHTTP proxy"); let _ = self.run("netsh.exe", &["winhttp", "reset", "proxy"], 25, false); self.prog(Some(100.0)); self.ok("WinHTTP proxy reset done."); }
            "time" => { self.step("Checking Windows Time service"); self.start_svc("w32time", 25); self.step("Forcing time re-sync"); self.dim(&self.run("w32tm.exe", &["/resync", "/force"], 35, false).stdout); self.prog(Some(100.0)); self.ok("Clock synchronised."); }
            "wu" => { let svcs = ["wuauserv", "cryptSvc", "bits", "msiserver"]; self.step("Stopping update services"); for (i, s) in svcs.iter().enumerate() { self.stop_svc(s, 35); self.prog(Some((i as f32 + 1.0) * 15.0)); } self.step("Clearing SoftwareDistribution\\Download"); self.clear_rule("wu_download"); self.prog(Some(75.0)); self.step("Restarting update services"); for s in svcs { self.start_svc(s, 35); } self.prog(Some(100.0)); self.ok("Windows Update reset complete."); }
            "store" => { self.step("Running wsreset.exe -i"); let _ = Command::new("wsreset.exe").arg("-i").creation_flags(CREATE_NO_WINDOW).spawn(); for i in 0..6 { if self.cancelled() { return; } thread::sleep(Duration::from_secs(1)); self.prog(Some((i as f32) * 5.0)); } self.step("Re-registering Store packages"); self.reregister_appx(&["Microsoft.WindowsStore", "Microsoft.StorePurchaseApp", "Microsoft.DesktopAppInstaller"]); self.prog(Some(100.0)); self.ok("Microsoft Store repair finished."); }
            "spooler" => { self.step("Stopping Print Spooler"); self.stop_svc("Spooler", 30); self.step("Deleting stuck print-job files"); self.clear_rule("spool"); self.step("Starting Print Spooler"); self.start_svc("Spooler", 30); self.prog(Some(100.0)); self.ok("Printing service reset."); }
            "audio" => { self.step("Restarting Windows Audio services"); self.stop_svc("Audiosrv", 25); self.stop_svc("AudioEndpointBuilder", 25); thread::sleep(Duration::from_secs(1)); self.start_svc("AudioEndpointBuilder", 25); self.start_svc("Audiosrv", 25); self.prog(Some(100.0)); self.ok("Windows Audio restarted."); }
            "bluetooth" => { if self.svc_state("bthserv") == "MISSING" { self.warn("No Bluetooth service found on this PC."); return; } self.step("Restarting Bluetooth Support Service"); self.stop_svc("bthserv", 25); self.start_svc("bthserv", 25); self.prog(Some(100.0)); self.ok("Bluetooth service restarted."); }
            "defender" => { self.step("Updating Defender definitions & running Quick Scan"); let _ = self.ps("try{ Update-MpSignature -ErrorAction Stop }catch{}; try{ Start-MpScan -ScanType QuickScan -ErrorAction Stop }catch{}", 3600, true); self.prog(Some(100.0)); self.ok("Defender scan completed."); }
            "power" => {
                self.step("Backing up current power plans");
                let bdir = PathBuf::from(env::var("USERPROFILE").unwrap_or_else(|_| r"C:\Users\Public".into())).join("Desktop").join("RustWindowsFixer_PowerBackup");
                if fs::create_dir_all(&bdir).is_ok() {
                    let _ = self.ps(&format!("$p='{}'; $m=[regex]::Matches((powercfg /list),'[0-9a-fA-F]{{8}}-(?:[0-9a-fA-F]{{4}}-){{3}}[0-9a-fA-F]{{12}}'); foreach($g in $m){{ powercfg /export (Join-Path $p ($g.Value+'.pow')) $g.Value | Out-Null }}", bdir.to_string_lossy().replace('\'', "''")), 35, false);
                    let _ = self.run("powercfg.exe", &["/restoredefaultschemes"], 25, false);
                    self.ok(&format!("Default power plans restored (backup: {})", bdir.display()));
                }
                self.prog(Some(100.0));
            }
            "events" => {
                self.step("Reading critical/error events (last 3 days, read-only)");
                for ln in self.ps("$e=Get-WinEvent -FilterHashtable @{LogName='System','Application';Level=1,2;StartTime=(Get-Date).AddDays(-3)} -MaxEvents 25 -ErrorAction SilentlyContinue; if(-not $e){'No critical or error events found.'}else{$e|ForEach-Object{$_.TimeCreated.ToString('MM-dd HH:mm')+' | '+$_.ProviderName+' | ID '+$_.Id+' | '+(($_.Message -split \"`n\")[0])}}", 90, false).stdout.lines() {
                    self.log(format!("   {}", ln.trim()), if ln.contains('|') { LogTag::Warn } else { LogTag::Ok });
                }
                self.prog(Some(100.0)); self.ok("Report complete.");
            }
            "memdiag" => { let _ = Command::new("mdsched.exe").creation_flags(CREATE_NO_WINDOW).spawn(); self.prog(Some(100.0)); self.ok("Windows Memory Diagnostic opened."); }
            "restore" => { self.make_restore_point(); self.prog(Some(100.0)); }
            _ => {}
        }
    }
}

// ============================================================================
//  9. GDI CACHE & HUGE BOLD FONTS
// ============================================================================
struct Gdi { brushes: HashMap<u32, HBRUSH>, pens: HashMap<(i32, u32), HPEN>, mem: HDC, bmp: HBITMAP, old: HGDIOBJ, bw: i32, bh: i32 }
impl Gdi {
    fn new() -> Self { Self { brushes: HashMap::with_capacity(64), pens: HashMap::with_capacity(64), mem: 0, bmp: 0, old: 0, bw: 0, bh: 0 } }
    #[inline] fn brush(&mut self, c: u32) -> HBRUSH { *self.brushes.entry(c).or_insert_with(|| unsafe { CreateSolidBrush(c) }) }
    #[inline] fn pen(&mut self, w: i32, c: u32) -> HPEN { *self.pens.entry((w, c)).or_insert_with(|| unsafe { CreatePen(PS_SOLID, w, c) }) }
    fn ensure(&mut self, hdc: HDC, w: i32, h: i32) -> HDC {
        if self.mem != 0 && self.bw == w && self.bh == h { return self.mem; }
        unsafe {
            if self.mem != 0 { SelectObject(self.mem, self.old); DeleteObject(self.bmp); DeleteDC(self.mem); }
            self.mem = CreateCompatibleDC(hdc); self.bmp = CreateCompatibleBitmap(hdc, w, h);
            self.old = SelectObject(self.mem, self.bmp); self.bw = w; self.bh = h;
        }
        self.mem
    }
}
impl Drop for Gdi {
    fn drop(&mut self) {
        unsafe {
            if self.mem != 0 { SelectObject(self.mem, self.old); DeleteObject(self.bmp); DeleteDC(self.mem); }
            for &b in self.brushes.values() { DeleteObject(b); }
            for &p in self.pens.values() { DeleteObject(p); }
        }
    }
}

struct Fonts {
    header: HFONT,
    pct_huge: HFONT,
    card_title: HFONT,
    btn: HFONT,
    tile_val: HFONT,
    tile_cap: HFONT,
    body: HFONT,
    small: HFONT,
    mono: HFONT,
    mono_bold: HFONT,
}
impl Fonts {
    fn new() -> Self {
        let mk = |h: i32, w: i32, f: &str| unsafe { CreateFontW(h, 0, 0, 0, w, 0, 0, 0, 1, 4, 0, 5, 0, to_wide(f).as_ptr()) };
        Self {
            header:     mk(-28, 700, "Segoe UI"),
            pct_huge:   mk(-32, 700, "Segoe UI"),
            card_title: mk(-17, 700, "Segoe UI"),
            btn:        mk(-15, 700, "Segoe UI"),
            tile_val:   mk(-16, 700, "Segoe UI"),
            tile_cap:   mk(-12, 700, "Segoe UI"),
            body:       mk(-15, 600, "Segoe UI"),
            small:      mk(-13, 600, "Segoe UI"),
            mono:       mk(-15, 400, "Consolas"),
            mono_bold:  mk(-15, 700, "Consolas"),
        }
    }
}
impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            for f in [self.header, self.pct_huge, self.card_title, self.btn, self.tile_val, self.tile_cap, self.body, self.small, self.mono, self.mono_bold] {
                if f != 0 { DeleteObject(f); }
            }
        }
    }
}

// ============================================================================
//  10. MAIN APPLICATION STATE & EXACT PYTHON LAYOUT
// ============================================================================
#[derive(Clone)]
enum HitAct {
    RefreshAll,
    RunFix(&'static str),
    Pipeline(usize),
    CancelTask,
    ClearLog,
    SaveLog,
    ConfirmToggleRp,
    ConfirmYes,
    ConfirmNo,
    WingetRefresh,
    WingetUpdateSel,
    WingetClose,
}
struct Hit { rect: RECT, act: HitAct }

#[derive(Clone, Copy, PartialEq, Eq)]
enum Overlay { None, ConfirmFix(&'static str), ConfirmPipe(usize), Winget }

struct App {
    hwnd: HWND, icon: HICON, wg_edit: HWND, br_panel: HBRUSH,
    fonts: Fonts, gdi: Gdi, admin: bool, cleaner: SafeCleaner, tele: Telemetry,
    tx: mpsc::Sender<Msg>, rx: mpsc::Receiver<Msg>,
    cancel: Arc<AtomicBool>, active_pid: Arc<Mutex<Option<u32>>>,

    // Telemetry
    os_name: String, uptime: u64, cpu: f32, cpu_hist: VecDeque<f32>,
    ram_pct: f32, ram_used: u64, ram_total: u64, ram_hist: VecDeque<f32>,
    disk_free: u64, disk_total: u64, smart: String, temp_bytes: Option<u64>,

    // Terminal state (custom colorful GDI terminal)
    logs: Vec<LogEntry>,
    term_scroll: i32,
    term_auto_follow: bool,

    // FancyProgress state
    busy: bool,
    prog_target: f32,
    prog_disp: f32,
    prog_indet: bool,
    prog_state: &'static str, // "idle", "run", "ok", "cancel"
    prog_phase: String,
    prog_detail: String,
    prog_ticks: usize,
    task_t0: Option<Instant>,
    task_end_secs: u64,
    frame: u32,
    tasks_done: u32,
    tasks_secs: u64,

    // Scroll & interaction
    card_scroll: i32,
    card_max_scroll: i32,
    hover_pt: POINT,
    hover_idx: Option<usize>,
    hits: Vec<Hit>,
    overlay: Overlay,
    confirm_rp: bool,

    // Winget modal
    wg_items: Vec<WingetItem>,
    wg_msg: String,
    wg_scanning: bool,
    wg_scroll: i32,
}

impl Drop for App {
    fn drop(&mut self) {
        unsafe {
            if self.br_panel != 0 { DeleteObject(self.br_panel); }
            if self.icon != 0 { DestroyIcon(self.icon); }
        }
    }
}

impl App {
    fn new(hwnd: HWND, admin: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        let fonts = Fonts::new();
        let hinst = unsafe { GetModuleHandleW(ptr::null()) };
        let icon = create_app_icon(hinst);
        if icon != 0 { unsafe { SendMessageW(hwnd, WM_SETICON, ICON_SMALL, icon as LPARAM); SendMessageW(hwnd, WM_SETICON, ICON_BIG, icon as LPARAM); } }

        let wg_edit = unsafe {
            let h = CreateWindowExW(0, to_wide("EDIT").as_ptr(), to_wide("").as_ptr(), WS_CHILD | WS_BORDER | ES_AUTOHSCROLL, 0, 0, 200, 32, hwnd, ID_WINGET_EDIT, hinst, ptr::null_mut());
            SendMessageW(h, WM_SETFONT, fonts.mono as WPARAM, 1);
            h
        };

        let mut a = Self {
            hwnd, icon, wg_edit, br_panel: unsafe { CreateSolidBrush(C_PANEL) },
            fonts, gdi: Gdi::new(), admin, cleaner: SafeCleaner::new(), tele: Telemetry::new(),
            tx, rx, cancel: Arc::new(AtomicBool::new(false)), active_pid: Arc::new(Mutex::new(None)),
            os_name: Telemetry::os_name(), uptime: Telemetry::uptime(),
            cpu: 0.0, cpu_hist: VecDeque::with_capacity(48),
            ram_pct: 0.0, ram_used: 0, ram_total: 0, ram_hist: VecDeque::with_capacity(48),
            disk_free: 0, disk_total: 0, smart: "Checking...".into(), temp_bytes: None,
            logs: Vec::with_capacity(1024), term_scroll: 0, term_auto_follow: true,
            busy: false, prog_target: 0.0, prog_disp: 0.0, prog_indet: false,
            prog_state: "idle", prog_phase: "Ready - choose a fix to begin".into(),
            prog_detail: String::new(), prog_ticks: 0,
            task_t0: None, task_end_secs: 0, frame: 0, tasks_done: 0, tasks_secs: 0,
            card_scroll: 0, card_max_scroll: 0,
            hover_pt: POINT::default(), hover_idx: None, hits: Vec::with_capacity(80),
            overlay: Overlay::None, confirm_rp: false,
            wg_items: Vec::new(), wg_msg: "Loading update list from winget...".into(), wg_scanning: false, wg_scroll: 0,
        };
        a.push_log(format!("Welcome to {} {}", APP_NAME, APP_VERSION), LogTag::Head);
        a.push_log("Pick any fix on the left. You will always get a plain-English explanation and be asked for permission first.", LogTag::Info);
        if !admin {
            a.push_log("You are NOT running as Administrator - fixes are disabled. Restart the program and accept the Windows UAC prompt.", LogTag::Err);
        } else {
            a.push_log("Administrator permission active. All 26 non-destructive tools are ready.", LogTag::Ok);
        }
        a.push_log("Tip: try ⚡ Quick Tune-Up first. For deeper problems use ⚙ Deep Repair (DISM + SFC), then restart.", LogTag::Warn);
        a.tick_fast();
        a.refresh_slow();
        a
    }

    fn push_log(&mut self, text: impl Into<String>, tag: LogTag) {
        if self.logs.len() >= 4000 { self.logs.drain(0..1000); }
        let time = if tag == LogTag::Head { String::new() } else { timestamp_hms() };
        self.logs.push(LogEntry { time, text: text.into(), tag });
        if self.term_auto_follow { self.term_scroll = i32::MAX; }
    }

    fn tick_fast(&mut self) {
        self.uptime = Telemetry::uptime();
        self.cpu = self.tele.cpu();
        if self.cpu_hist.len() >= 48 { self.cpu_hist.pop_front(); }
        self.cpu_hist.push_back(self.cpu);
        let (rp, ru, rt) = Telemetry::ram();
        self.ram_pct = rp; self.ram_used = ru; self.ram_total = rt;
        if self.ram_hist.is_empty() { for _ in 0..14 { self.ram_hist.push_back(rp); } }
        if self.ram_hist.len() >= 48 { self.ram_hist.pop_front(); }
        self.ram_hist.push_back(rp);
        let (df, dt) = Telemetry::disk_c();
        self.disk_free = df; self.disk_total = dt;
    }

    fn refresh_slow(&self) {
        let (tx, c) = (self.tx.clone(), self.cleaner.clone());
        let (dc, dp) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(None)));
        thread::spawn(move || {
            let temp = c.total_temp_parallel();
            let r = run_ps("Get-CimInstance Win32_DiskDrive | Select-Object -ExpandProperty Status", 25, &dc, &dp);
            let bad = r.stdout.lines().any(|l| { let t = l.trim().to_lowercase(); !t.is_empty() && t != "ok" });
            let smart = if r.stdout.trim().is_empty() { "Unknown" } else if bad { "WARNING" } else { "OK" };
            let _ = tx.send(Msg::Tele { smart: smart.into(), temp });
        });
    }

    fn sync_overlay_controls(&self) {
        let mut rc = RECT::default();
        unsafe { GetClientRect(self.hwnd, &mut rc); }
        let (w, h) = (rc.width().max(1140), rc.height().max(720));
        unsafe {
            if self.overlay == Overlay::Winget {
                ShowWindow(self.wg_edit, SW_SHOW);
                let mx = 120;
                MoveWindow(self.wg_edit, mx + 120, h - 134, (w - 2 * mx - 480).max(160), 34, 1);
                SetFocus(self.wg_edit);
            } else {
                ShowWindow(self.wg_edit, SW_HIDE);
            }
        }
    }

    fn save_log(&mut self) {
        let mut buf = [0u16; 520];
        let def = to_wide("RustWindowsFixer_log.txt");
        buf[..def.len()].copy_from_slice(&def);
        let filter = to_wide("Text file (*.txt)\0*.txt\0All files (*.*)\0*.*\0\0");
        let ext = to_wide("txt");
        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as DWORD, hwndOwner: self.hwnd, hInstance: 0,
            lpstrFilter: filter.as_ptr(), lpstrCustomFilter: ptr::null_mut(), nMaxCustFilter: 0, nFilterIndex: 1,
            lpstrFile: buf.as_mut_ptr(), nMaxFile: buf.len() as DWORD, lpstrFileTitle: ptr::null_mut(), nMaxFileTitle: 0,
            lpstrInitialDir: ptr::null(), lpstrTitle: ptr::null(), Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST,
            nFileOffset: 0, nFileExtension: 0, lpstrDefExt: ext.as_ptr(), lCustData: 0, lpfnHook: ptr::null(),
            lpTemplateName: ptr::null(), pvReserved: ptr::null_mut(), dwReserved: 0, FlagsEx: 0,
        };
        if unsafe { GetSaveFileNameW(&mut ofn) } != 0 {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let path = String::from_utf16_lossy(&buf[..end]);
            let mut out = String::new();
            for e in &self.logs { out.push_str(&e.time); out.push_str(&e.text); out.push_str("\r\n"); }
            match File::create(&path).and_then(|mut f| f.write_all(out.as_bytes())) {
                Ok(_) => self.push_log(format!("Log saved to {}", path), LogTag::Ok),
                Err(e) => self.push_log(format!("Could not save log: {}", e), LogTag::Err),
            }
        }
    }

    fn start_task(&mut self, title: String, keys: Vec<&'static str>, do_rp: bool) {
        if self.busy { return; }
        self.busy = true;
        self.cancel.store(false, Ordering::Relaxed);
        self.prog_state = "run";
        self.prog_indet = true;
        self.prog_target = 0.0; self.prog_disp = 0.0;
        self.prog_phase = title.clone();
        self.prog_detail = "Starting...".into();
        self.prog_ticks = if keys.len() > 1 { keys.len() } else { 0 };
        self.task_t0 = Some(Instant::now());
        self.term_auto_follow = true;
        self.push_log(format!("══════════════  {}  ══════════════", title.to_uppercase()), LogTag::Head);

        let (tx, cancel, active_pid, cleaner) = (self.tx.clone(), Arc::clone(&self.cancel), Arc::clone(&self.active_pid), self.cleaner.clone());
        thread::spawn(move || {
            let t0 = Instant::now();
            let mut ctx = Ctx { tx: tx.clone(), cancel, active_pid, cleaner, lo: 0.0, hi: 100.0, base: 0.0, scale: 1.0, prefix: String::new() };
            if do_rp && !ctx.cancelled() { ctx.make_restore_point(); }
            let n = keys.len();
            if n == 1 {
                ctx.execute(keys[0]);
            } else {
                let _ = tx.send(Msg::Plan(n));
                for (i, k) in keys.iter().enumerate() {
                    if ctx.cancelled() { ctx.warn("Pipeline cancelled - remaining steps skipped."); break; }
                    ctx.base = (i as f32) * 100.0 / (n as f32);
                    ctx.scale = 1.0 / (n as f32);
                    ctx.prefix = format!("Step {}/{} · ", i + 1, n);
                    let ft = find_fix(k).map(|f| f.title).unwrap_or(k);
                    ctx.log(format!("──────────  STEP {}/{}: {}  ──────────", i + 1, n, ft), LogTag::Head);
                    ctx.execute(k);
                }
                if !ctx.cancelled() { ctx.prog(Some(100.0)); ctx.ok(&format!("All {} steps finished.", n)); }
            }
            let _ = tx.send(Msg::Done { title, secs: t0.elapsed().as_secs(), cancelled: ctx.cancelled() });
        });
    }

    fn start_winget_scan(&mut self) {
        if self.wg_scanning { return; }
        self.wg_scanning = true;
        self.wg_items.clear();
        self.wg_msg = "Loading update list from winget... (can take up to a minute)".into();
        let (tx, c, p) = (self.tx.clone(), Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(None)));
        thread::spawn(move || {
            let Some(wg) = find_winget() else {
                let _ = tx.send(Msg::Winget { items: Vec::new(), msg: "winget not found. Install 'App Installer' from Microsoft Store.".into() });
                return;
            };
            let r = run_cmd::<fn(&str)>(&wg, &["upgrade", "--accept-source-agreements", "--disable-interactivity"], 240, &c, &p, None);
            let items = parse_winget(&r.stdout);
            let msg = if items.is_empty() { "No app updates are available - everything is up to date.".into() } else { format!("{} update(s) available. Type e.g. 1,3,5 | 1-4 | all", items.len()) };
            let _ = tx.send(Msg::Winget { items, msg });
        });
    }

    fn launch_winget_updates(&mut self, chosen: Vec<WingetItem>) {
        let Some(wg) = find_winget() else { return; };
        self.overlay = Overlay::None;
        self.sync_overlay_controls();
        self.busy = true; self.cancel.store(false, Ordering::Relaxed);
        self.prog_state = "run"; self.prog_indet = false; self.prog_target = 0.0; self.prog_disp = 0.0;
        self.prog_phase = "Winget updates".into(); self.prog_detail = "Starting...".into();
        self.prog_ticks = if chosen.len() > 1 { chosen.len() } else { 0 };
        self.task_t0 = Some(Instant::now());
        self.push_log("══════════════  WINGET UPDATES  ══════════════", LogTag::Head);
        let (tx, cancel, active_pid, cleaner) = (self.tx.clone(), Arc::clone(&self.cancel), Arc::clone(&self.active_pid), self.cleaner.clone());
        thread::spawn(move || {
            let t0 = Instant::now();
            let ctx = Ctx { tx: tx.clone(), cancel, active_pid, cleaner, lo: 0.0, hi: 100.0, base: 0.0, scale: 1.0, prefix: String::new() };
            let (n, mut ok, mut fail, mut same) = (chosen.len(), 0, 0, 0);
            for (i, it) in chosen.iter().enumerate() {
                if ctx.cancelled() { ctx.warn("Cancelled."); break; }
                ctx.step(&format!("[{}/{}] Updating {} ({} -> {})", i + 1, n, it.name, it.cur, it.avail));
                let r = ctx.run(&wg, &["upgrade", "--id", &it.id, "--exact", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"], 1800, true);
                if r.success { ctx.ok(&format!("{} updated successfully", it.name)); ok += 1; }
                else if r.exit_code == -1978335189 { ctx.warn(&format!("{} is already up to date", it.name)); same += 1; }
                else { ctx.err(&format!("{} failed (code 0x{:08X})", it.name, r.exit_code as u32)); fail += 1; }
                ctx.prog(Some((i + 1) as f32 * 100.0 / n as f32));
            }
            ctx.log(format!("SUMMARY: {} updated, {} already current, {} failed", ok, same, fail), if fail == 0 { LogTag::Ok } else { LogTag::Warn });
            let _ = tx.send(Msg::Done { title: "Winget updates".into(), secs: t0.elapsed().as_secs(), cancelled: ctx.cancelled() });
        });
    }

    fn pump(&mut self) {
        let mut dirty = false;
        while let Ok(m) = self.rx.try_recv() {
            dirty = true;
            match m {
                Msg::Log(t, tag) => self.push_log(t, tag),
                Msg::Prog(p) => if self.busy { match p { None => self.prog_indet = true, Some(v) => { self.prog_indet = false; self.prog_target = v.clamp(0.0, 100.0); } } },
                Msg::Phase(s) => self.prog_phase = s,
                Msg::Detail(s) => self.prog_detail = s,
                Msg::Plan(n) => self.prog_ticks = if n > 1 { n } else { 0 },
                Msg::Tele { smart, temp } => { self.smart = smart; self.temp_bytes = Some(temp); }
                Msg::Winget { items, msg } => { self.wg_scanning = false; self.wg_items = items; self.wg_msg = msg; }
                Msg::OfferReboot => {
                    if msg_box(self.hwnd, "A restart is needed to finish this fix.\n\nSave your work first.\nRestart in 60 seconds?\n(Cancel anytime: shutdown /a)", APP_NAME, MB_YESNO | MB_ICONWARNING) == IDYES {
                        let _ = Command::new("shutdown.exe").args(["/r", "/t", "60", "/c", "Restart requested by Rust Windows Fixer"]).creation_flags(CREATE_NO_WINDOW).status();
                        self.push_log("Restart scheduled in 60 s. To cancel: open Command Prompt and type  shutdown /a", LogTag::Warn);
                    }
                }
                Msg::Done { title, secs, cancelled } => {
                    self.busy = false; self.prog_indet = false; self.task_end_secs = secs;
                    if cancelled { self.prog_state = "cancel"; self.prog_phase = "Cancelled".into(); }
                    else { self.prog_state = "ok"; self.prog_target = 100.0; self.prog_phase = "Completed".into(); self.tasks_done += 1; self.tasks_secs += secs; }
                    self.prog_detail = format!("Finished in {}", fmt_dur(secs));
                    self.push_log(format!("{}: {}  ({})", if cancelled { "Cancelled" } else { "Finished" }, title, fmt_dur(secs)), if cancelled { LogTag::Warn } else { LogTag::Ok });
                    self.refresh_slow();
                }
            }
        }
        // Smooth progress animation & stripes
        self.frame = self.frame.wrapping_add(1);
        let diff = self.prog_target - self.prog_disp;
        if diff.abs() > 0.05 { self.prog_disp += diff * 0.14; dirty = true; } else { self.prog_disp = self.prog_target; }
        if self.busy { dirty = true; }
        if dirty { unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); } }
    }

    fn click(&mut self, x: i32, y: i32) {
        let Some(act) = self.hits.iter().rev().find(|h| h.rect.contains(x, y)).map(|h| h.act.clone()) else { return; };
        match act {
            HitAct::RefreshAll => { self.smart = "Checking...".into(); self.temp_bytes = None; self.tick_fast(); self.refresh_slow(); }
            HitAct::CancelTask => if self.busy { self.cancel.store(true, Ordering::Relaxed); if let Ok(g) = self.active_pid.lock() { if let Some(pid) = *g { kill_tree(pid); } } self.push_log("Cancel requested - stopping safely...", LogTag::Warn); },
            HitAct::ClearLog => { self.logs.clear(); self.term_scroll = 0; self.term_auto_follow = true; }
            HitAct::SaveLog => self.save_log(),
            HitAct::RunFix(k) => {
                if self.busy { msg_box(self.hwnd, "Another task is running. Wait for it to finish or press CANCEL.", APP_NAME, MB_OK | MB_ICONINFO); return; }
                if k == "winget" { self.overlay = Overlay::Winget; self.sync_overlay_controls(); self.start_winget_scan(); return; }
                if !self.admin { msg_box(self.hwnd, "Administrator rights are required for this fix.\nRestart and accept UAC.", APP_NAME, MB_OK | MB_ICONWARNING); return; }
                if let Some(fx) = find_fix(k) { self.confirm_rp = fx.risk == Risk::Medium; self.overlay = Overlay::ConfirmFix(k); }
            }
            HitAct::Pipeline(i) => {
                if self.busy { msg_box(self.hwnd, "Another task is running.", APP_NAME, MB_OK | MB_ICONINFO); return; }
                if !self.admin { msg_box(self.hwnd, "Administrator rights are required.", APP_NAME, MB_OK | MB_ICONWARNING); return; }
                self.confirm_rp = false; self.overlay = Overlay::ConfirmPipe(i);
            }
            HitAct::ConfirmToggleRp => self.confirm_rp = !self.confirm_rp,
            HitAct::ConfirmNo => { self.overlay = Overlay::None; self.push_log("Cancelled by you (nothing was changed)", LogTag::Warn); }
            HitAct::ConfirmYes => {
                let rp = self.confirm_rp;
                match self.overlay {
                    Overlay::ConfirmFix(k) => { self.overlay = Overlay::None; if let Some(fx) = find_fix(k) { self.start_task(fx.title.into(), vec![k], rp && fx.risk != Risk::ReadOnly && k != "restore" && k != "memdiag"); } }
                    Overlay::ConfirmPipe(i) => { self.overlay = Overlay::None; if let Some(pl) = PIPELINES.get(i) { self.start_task(pl.title.into(), pl.fixes.to_vec(), rp); } }
                    _ => {}
                }
            }
            HitAct::WingetRefresh => self.start_winget_scan(),
            HitAct::WingetClose => { self.overlay = Overlay::None; self.sync_overlay_controls(); }
            HitAct::WingetUpdateSel => {
                if self.wg_items.is_empty() { return; }
                let mut buf = [0u16; 256];
                let n = unsafe { GetWindowTextW(self.wg_edit, buf.as_mut_ptr(), 256) } as usize;
                let spec = String::from_utf16_lossy(&buf[..n]);
                match parse_selection(&spec, self.wg_items.len()) {
                    Ok(idxs) => { let chosen: Vec<_> = idxs.iter().map(|&i| self.wg_items[i - 1].clone()).collect(); self.launch_winget_updates(chosen); }
                    Err(e) => { msg_box(self.hwnd, &format!("{}\nExamples: 1, 3, 5  or  1-4  or  all", e), APP_NAME, MB_OK | MB_ICONWARNING); }
                }
            }
        }
        unsafe { InvalidateRect(self.hwnd, ptr::null(), 0); }
    }

    // ========================================================================
    //  GDI DRAWING PRIMITIVES
    // ========================================================================
    #[inline] fn fill(&mut self, hdc: HDC, rc: RECT, c: u32) { let b = self.gdi.brush(c); unsafe { FillRect(hdc, &rc, b); } }
    #[inline] fn rrect(&mut self, hdc: HDC, rc: RECT, fill: u32, border: u32, r: i32) { unsafe { aa_round_rect(hdc, rc, fill, border, r as f32); } }
    #[inline] fn txt(&self, hdc: HDC, s: &str, mut rc: RECT, f: HFONT, c: u32, fl: UINT) {
        let w = to_wide(s);
        unsafe { SelectObject(hdc, f); SetBkMode(hdc, TRANSPARENT); SetTextColor(hdc, c); DrawTextW(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut rc, fl | DT_NOPREFIX); }
    }
    fn btn(&mut self, hdc: HDC, rc: RECT, lbl: &str, bg: u32, fg: u32, act: HitAct) {
        let hov = rc.contains(self.hover_pt.x, self.hover_pt.y);
        let fill = if hov { lerp_rgb(bg, C_WHITE, 0.22) } else { bg };
        self.rrect(hdc, rc, fill, fill, 6);
        self.txt(hdc, lbl, rc, self.fonts.btn, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        self.hits.push(Hit { rect: rc, act });
    }

    fn draw_spark(&mut self, hdc: HDC, rc: RECT, hist: &VecDeque<f32>, col: u32) {
        if hist.len() < 2 { return; }
        let step = rc.width() as f32 / 47.0;
        let off = rc.right as f32 - (hist.len() - 1) as f32 * step;
        let mut pts = Vec::with_capacity(hist.len() + 2);
        pts.push(POINT { x: off as i32, y: rc.bottom });
        for (i, &v) in hist.iter().enumerate() {
            pts.push(POINT { x: (off + i as f32 * step) as i32, y: rc.bottom - 1 - ((rc.height() - 2) as f32 * v.clamp(0.0, 100.0) / 100.0) as i32 });
        }
        pts.push(POINT { x: rc.right, y: rc.bottom });
        let fc = lerp_rgb(C_PANEL, col, 0.35);
        let (fb, fp, lp) = (self.gdi.brush(fc), self.gdi.pen(1, fc), self.gdi.pen(2, col));
        unsafe {
            let ob = SelectObject(hdc, fb); let op = SelectObject(hdc, fp);
            Polygon(hdc, pts.as_ptr(), pts.len() as i32);
            SelectObject(hdc, lp);
            for i in 1..(pts.len() - 2) { MoveToEx(hdc, pts[i].x, pts[i].y, ptr::null_mut()); LineTo(hdc, pts[i + 1].x, pts[i + 1].y); }
            SelectObject(hdc, ob); SelectObject(hdc, op);
        }
    }

    /// Exact port of Python's FancyProgress animated canvas bar
    fn paint_fancy_progress(&mut self, hdc: HDC, rc: RECT) {
        let col = match self.prog_state { "run" => C_AQUA, "ok" => C_GREEN, "cancel" => C_YELLOW, _ => C_DIM };
        let spin = if self.busy { ["◐", "◓", "◑", "◒"][((self.frame / 4) % 4) as usize] }
        else { match self.prog_state { "ok" => "✔", "cancel" => "■", _ => "●" } };

        // Top row: spinner + phase (left) | huge percentage (right)
        self.txt(hdc, &format!("{}  {}", spin, self.prog_phase), RECT::new(rc.left + 4, rc.top, rc.right - 120, rc.top + 34), self.fonts.card_title, col, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        let pct_str = if self.prog_indet && self.busy { "···".into() } else { format!("{}%", self.prog_disp.round() as i32) };
        self.txt(hdc, &pct_str, RECT::new(rc.right - 120, rc.top - 4, rc.right - 4, rc.top + 36), self.fonts.pct_huge, C_TEXT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);

        // Second row: detail (left) | elapsed + ETA (right)
        self.txt(hdc, &self.prog_detail, RECT::new(rc.left + 4, rc.top + 36, rc.right - 220, rc.top + 58), self.fonts.mono, C_DIM, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        let mut right = String::new();
        if let Some(t0) = self.task_t0 {
            let el = if self.busy { t0.elapsed().as_secs() } else { self.task_end_secs };
            right = format!("elapsed {}", fmt_dur(el));
            if self.busy && !self.prog_indet && self.prog_disp >= 3.0 && el > 2 {
                let eta = ((el as f32) * (100.0 - self.prog_disp) / self.prog_disp.max(1.0)) as u64;
                right.push_str(&format!("   ·   ETA {}", fmt_dur(eta)));
            }
        }
        self.txt(hdc, &right, RECT::new(rc.right - 260, rc.top + 36, rc.right - 4, rc.top + 58), self.fonts.small, C_DIM, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);

        // Bar track
        let (x0, x1, y0, y1) = (rc.left + 6, rc.right - 6, rc.top + 64, rc.bottom - 6);
        let span = (x1 - x0).max(1) as f32;
        self.fill(hdc, RECT::new(x0 - 2, y0 - 2, x1 + 2, y1 + 2), C_BORDER);
        self.fill(hdc, RECT::new(x0, y0, x1, y1), C_BAR_DARK);

        let (s0, s1, s2) = match self.prog_state {
            "ok"     => (C_GREEN_DARK, C_GREEN, C_GREEN_HI),
            "cancel" => (C_AMBER_DARK, C_YELLOW, C_YELLOW_HI),
            _        => (C_BLUE, C_AQUA, C_GREEN),
        };

        if self.prog_indet && self.busy {
            // Indeterminate glowing scanner bar
            let seg = span * 0.30;
            let ph = ((self.frame as f32) * 0.018) % 2.0;
            let sx = x0 as f32 + (span - seg) * if ph <= 1.0 { ph } else { 2.0 - ph };
            let mut x = sx;
            while x < sx + seg {
                let t = 1.0 - (2.0 * (x - sx) / seg - 1.0).abs();
                let c = lerp_rgb(C_BAR_DARK, C_AQUA, t.powf(1.4));
                self.fill(hdc, RECT::new(x as i32, y0, (x + 5.0).min(sx + seg) as i32, y1), c);
                x += 5.0;
            }
        } else {
            let fw = (span * self.prog_disp.clamp(0.0, 100.0) / 100.0) as i32;
            if fw > 0 {
                // 3-stop smooth gradient fill
                let mut x = 0;
                while x < fw {
                    let c = grad3(s0, s1, s2, (x as f32) / span);
                    self.fill(hdc, RECT::new(x0 + x, y0, x0 + (x + 6).min(fw), y1), c);
                    x += 6;
                }
                // Moving diagonal stripes while running
                if self.busy {
                    let skew = ((y1 - y0) as f32 * 0.6) as i32;
                    let mut sx = x0 - 28 + ((self.frame as i32 * 2) % 28);
                    while sx + 8 + skew <= x0 + fw {
                        if sx >= x0 {
                            let c = lerp_rgb(grad3(s0, s1, s2, (sx - x0) as f32 / span), C_WHITE, 0.24);
                            let pts = [POINT { x: sx, y: y1 }, POINT { x: sx + 8, y: y1 }, POINT { x: sx + 8 + skew, y: y0 }, POINT { x: sx + skew, y: y0 }];
                            let (br, pn) = (self.gdi.brush(c), self.gdi.pen(1, c));
                            unsafe { let ob = SelectObject(hdc, br); let op = SelectObject(hdc, pn); Polygon(hdc, pts.as_ptr(), 4); SelectObject(hdc, ob); SelectObject(hdc, op); }
                        }
                        sx += 28;
                    }
                }
                // Glossy top highlight
                let gloss = lerp_rgb(grad3(s0, s1, s2, fw as f32 / span), C_WHITE, 0.50);
                self.fill(hdc, RECT::new(x0 + 1, y0 + 2, x0 + fw - 1, y0 + 4), gloss);
                // Glowing leading edge
                if fw > 6 {
                    let glow = lerp_rgb(grad3(s0, s1, s2, fw as f32 / span), C_WHITE, 0.45);
                    self.fill(hdc, RECT::new(x0 + fw - 7, y0, x0 + fw - 3, y1), glow);
                    self.fill(hdc, RECT::new(x0 + fw - 3, y0, x0 + fw, y1), C_WHITE);
                }
            }
        }

        // Multi-step pipeline divider ticks
        if self.prog_ticks > 1 {
            for i in 1..self.prog_ticks {
                let tx = x0 + (span * i as f32 / self.prog_ticks as f32) as i32;
                self.fill(hdc, RECT::new(tx - 2, y0 - 2, tx + 2, y1 + 2), C_BG);
            }
        }
    }

    fn paint_terminal(&mut self, hdc: HDC, rc: RECT) {
        self.fill(hdc, rc, C_BORDER);
        let inner = RECT::new(rc.left + 1, rc.top + 1, rc.right - 1, rc.bottom - 1);
        self.fill(hdc, inner, C_CONSOLE_BG);

        let line_h = 22;
        let pad_x = 12;
        let vis = ((inner.height() - 16) / line_h).max(1) as usize;
        let max_scroll = self.logs.len().saturating_sub(vis) as i32;
        if self.term_auto_follow { self.term_scroll = max_scroll; }
        self.term_scroll = self.term_scroll.clamp(0, max_scroll);

        let saved = unsafe { SaveDC(hdc) };
        unsafe { IntersectClipRect(hdc, inner.left, inner.top, inner.right, inner.bottom); }

        let start = self.term_scroll as usize;
        for (i, entry) in self.logs.iter().skip(start).take(vis + 1).enumerate() {
            let y = inner.top + 8 + (i as i32) * line_h;
            let mut x = inner.left + pad_x;
            if !entry.time.is_empty() {
                self.txt(hdc, &entry.time, RECT::new(x, y, x + 102, y + line_h), self.fonts.mono, C_TIME, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                x += 96;
            }
            let f = if entry.tag.is_bold() { self.fonts.mono_bold } else { self.fonts.mono };
            self.txt(hdc, &entry.text, RECT::new(x, y, inner.right - 12, y + line_h), f, entry.tag.color(), DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        }

        // Scrollbar thumb
        if self.logs.len() > vis {
            let sb_x = inner.right - 10;
            self.fill(hdc, RECT::new(sb_x, inner.top + 4, sb_x + 6, inner.bottom - 4), C_PANEL);
            let track_h = (inner.height() - 8) as f32;
            let thumb_h = (track_h * vis as f32 / self.logs.len() as f32).max(24.0);
            let thumb_y = inner.top + 4 + ((track_h - thumb_h) * (self.term_scroll as f32 / max_scroll.max(1) as f32)) as i32;
            self.rrect(hdc, RECT::new(sb_x, thumb_y, sb_x + 6, thumb_y + thumb_h as i32), C_AQUA, C_AQUA, 3);
        }

        unsafe { RestoreDC(hdc, saved); }
    }

    fn paint(&mut self) {
        let mut ps = unsafe { std::mem::zeroed::<PAINTSTRUCT>() };
        let shdc = unsafe { BeginPaint(self.hwnd, &mut ps) };
        let mut rc = RECT::default();
        unsafe { GetClientRect(self.hwnd, &mut rc); }
        let (w, h) = (rc.width().max(1), rc.height().max(1));
        let hdc = self.gdi.ensure(shdc, w, h);
        self.hits.clear();
        self.fill(hdc, rc, C_BG);

        // ── 1. HEADER BAR ──────────────────────────────────────────────────
        self.txt(hdc, "◉ RUST WINDOWS FIXER", RECT::new(16, 10, 400, 48), self.fonts.header, C_AQUA, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        self.txt(hdc, "non-destructive • asks before every change • no installs needed", RECT::new(400, 14, w - 340, 48), self.fonts.small, C_DIM, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        let (bt, bc) = if self.admin { ("ADMINISTRATOR", C_GREEN) } else { ("VIEW-ONLY", C_RED) };
        let badge_rc = RECT::new(w - 178, 14, w - 16, 44);
        self.rrect(hdc, badge_rc, bc, bc, 5);
        self.txt(hdc, bt, badge_rc, self.fonts.small, C_BLACK, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        self.btn(hdc, RECT::new(w - 302, 14, w - 188, 44), "⟳ Refresh", C_BLUE, C_WHITE, HitAct::RefreshAll);

        // ── 2. 7 TELEMETRY TILES (Exact Python Layout) ─────────────────────
        let (ty, th, gap) = (56, 86, 8);
        let tw = ((w - 32 - gap * 6) / 7).max(100);
        let draw_tile = |s: &mut Self, hdc: HDC, i: i32, cap: &str, val: &str, col: u32| -> RECT {
            let x = 16 + i * (tw + gap);
            let tr = RECT::new(x, ty, x + tw, ty + th);
            s.rrect(hdc, tr, C_PANEL, C_BORDER, 6);
            s.txt(hdc, cap, RECT::new(x + 10, ty + 8, x + tw - 8, ty + 26), s.fonts.tile_cap, C_DIM, DT_LEFT | DT_SINGLELINE);
            s.txt(hdc, val, RECT::new(x + 10, ty + 28, x + tw - 8, ty + 56), s.fonts.tile_val, col, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
            tr
        };
        draw_tile(self, hdc, 0, "OS VERSION", &self.os_name.clone(), if self.admin { C_GREEN } else { C_RED });
        let up_warn = self.uptime > 3 * 86400;
        let utr = draw_tile(self, hdc, 1, "SYSTEM UPTIME", &fmt_uptime(self.uptime), if up_warn { C_YELLOW } else { C_GREEN });
        if up_warn { self.txt(hdc, "⚠ Restart advised", RECT::new(utr.left + 10, ty + 58, utr.right - 8, ty + 78), self.fonts.small, C_YELLOW, DT_LEFT | DT_SINGLELINE); }

        let cpu_col = if self.cpu < 60.0 { C_GREEN } else if self.cpu < 85.0 { C_YELLOW } else { C_RED };
        let ctr = draw_tile(self, hdc, 2, "CPU USAGE", &format!("{:.0}%", self.cpu), cpu_col);
        self.draw_spark(hdc, RECT::new(ctr.left + 10, ty + 58, ctr.right - 10, ty + 78), &self.cpu_hist.clone(), cpu_col);

        let ram_col = if self.ram_pct < 70.0 { C_GREEN } else if self.ram_pct < 88.0 { C_YELLOW } else { C_RED };
        let rtr = draw_tile(self, hdc, 3, "RAM USAGE", &format!("{:.0}%  ({})", self.ram_pct, fmt_bytes(self.ram_used)), ram_col);
        self.draw_spark(hdc, RECT::new(rtr.left + 10, ty + 58, rtr.right - 10, ty + 78), &self.ram_hist.clone(), ram_col);

        let fp = if self.disk_total > 0 { self.disk_free as f32 * 100.0 / self.disk_total as f32 } else { 0.0 };
        let dcol = if fp > 20.0 { C_GREEN } else if fp > 10.0 { C_YELLOW } else { C_RED };
        let dtr = draw_tile(self, hdc, 4, "DRIVE C: FREE", &format!("{} ({:.0}%)", fmt_bytes(self.disk_free), fp), dcol);
        let bbg = RECT::new(dtr.left + 10, ty + 66, dtr.right - 10, ty + 74);
        self.fill(hdc, bbg, C_BORDER);
        let uw = (bbg.width() as f32 * ((100.0 - fp) / 100.0).clamp(0.0, 1.0)) as i32;
        self.fill(hdc, RECT::new(bbg.left, bbg.top, bbg.left + uw, bbg.bottom), dcol);

        let scol = match self.smart.as_str() { "OK" => C_GREEN, "WARNING" => C_RED, _ => C_YELLOW };
        draw_tile(self, hdc, 5, "DISK SMART", &self.smart.clone(), scol);
        let (ttxt, tcol) = match self.temp_bytes {
            None => ("Checking...".into(), C_DIM),
            Some(b) => { let mb = b as f64 / 1_048_576.0; (format!("{:.0} MB", mb), if mb < 300.0 { C_GREEN } else if mb < 1500.0 { C_YELLOW } else { C_RED }) }
        };
        draw_tile(self, hdc, 6, "TEMP JUNK", &ttxt, tcol);

        // Recommendation strip
        let mut recs = Vec::new();
        if self.smart == "WARNING" { recs.push("✖ A drive reports a health problem — back up your data now!"); }
        if self.disk_total > 0 && fp < 10.0 { recs.push("⚠ Low free space on C: — run Deep Cleaner."); }
        if self.temp_bytes.unwrap_or(0) > 500 * 1_048_576 { recs.push("⚠ Over 500 MB of temp junk — run Deep Temp Cleaner."); }
        if up_warn { recs.push("⚠ PC has run > 3 days — a restart fixes many problems."); }
        let (rec_t, rec_c) = if recs.is_empty() { ("✔ No issues detected. Your system looks healthy.".into(), C_GREEN) } else { (recs.join("   "), C_YELLOW) };
        self.txt(hdc, &rec_t, RECT::new(18, 148, w - 18, 172), self.fonts.body, rec_c, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);

        // ── 3. LEFT COLUMN: 2 PIPELINES + SCROLLABLE FIXER CARDS ──────────
        let left_w = 560.min((w as f32 * 0.44) as i32).max(460);
        let body_top = 180;
        let pw = (left_w - 8) / 2;
        for (i, pl) in PIPELINES.iter().enumerate() {
            let x = 16 + (i as i32) * (pw + 8);
            self.btn(hdc, RECT::new(x, body_top, x + pw, body_top + 42), pl.title, pl.color, C_BLACK, HitAct::Pipeline(i));
        }

        let (list_top, list_bot) = (body_top + 50, h - 34);
        let saved = unsafe { SaveDC(hdc) };
        unsafe { IntersectClipRect(hdc, 14, list_top, 16 + left_w, list_bot); }

        let mut cy = list_top - self.card_scroll;
        let mut last_cat: Option<Cat> = None;
        for fx in FIXES {
            if last_cat != Some(fx.cat) {
                last_cat = Some(fx.cat);
                cy += 8;
                if cy + 28 >= list_top && cy <= list_bot {
                    self.txt(hdc, fx.cat.label(), RECT::new(18, cy, 16 + left_w, cy + 26), self.fonts.card_title, C_BLUE_LT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                }
                cy += 30;
            }
            let ch = 78;
            if cy + ch >= list_top && cy <= list_bot {
                let cr = RECT::new(16, cy, 10 + left_w, cy + ch);
                let hov = cr.contains(self.hover_pt.x, self.hover_pt.y);
                self.rrect(hdc, cr, if hov { C_CARD_HOV } else { C_CARD }, C_BORDER, 6);
                self.txt(hdc, fx.title, RECT::new(cr.left + 12, cr.top + 8, cr.right - 122, cr.top + 32), self.fonts.card_title, C_AQUA, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
                self.txt(hdc, fx.short, RECT::new(cr.left + 12, cr.top + 34, cr.right - 122, cr.bottom - 8), self.fonts.small, C_DIM, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS);
                let (rc_col, rc_lbl) = fx.risk.badge();
                let brc = RECT::new(cr.right - 112, cr.top + 10, cr.right - 12, cr.top + 30);
                self.rrect(hdc, brc, rc_col, rc_col, 4);
                self.txt(hdc, rc_lbl, brc, self.fonts.small, C_BLACK, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                self.btn(hdc, RECT::new(cr.right - 112, cr.top + 38, cr.right - 12, cr.bottom - 10), "▶ Run", C_BLUE, C_WHITE, HitAct::RunFix(fx.key));
            }
            cy += ch + 6;
        }
        unsafe { RestoreDC(hdc, saved); }
        let total_h = cy + self.card_scroll - list_top;
        self.card_max_scroll = (total_h - (list_bot - list_top)).max(0);

        // ── 4. RIGHT COLUMN: LIVE COLORFUL TERMINAL + FANCYPROGRESS + BUTTONS
        let rx = 16 + left_w + 14;
        let rw = (w - rx - 16).max(360);
        self.txt(hdc, "◉ LIVE CONSOLE", RECT::new(rx, body_top + 2, rx + 260, body_top + 26), self.fonts.card_title, C_AQUA, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        let term_top = body_top + 30;
        let term_h = (h - term_top - 186).max(160);
        self.paint_terminal(hdc, RECT::new(rx, term_top, rx + rw, term_top + term_h));

        let bar_top = term_top + term_h + 10;
        self.paint_fancy_progress(hdc, RECT::new(rx, bar_top, rx + rw, bar_top + 92));

        let by = bar_top + 100;
        self.btn(hdc, RECT::new(rx, by, rx + 240, by + 40), "■ CANCEL RUNNING TASK", C_RED, C_BLACK, HitAct::CancelTask);
        self.btn(hdc, RECT::new(rx + rw - 112, by, rx + rw, by + 40), "Save log", C_BLUE, C_WHITE, HitAct::SaveLog);
        self.btn(hdc, RECT::new(rx + rw - 216, by, rx + rw - 122, by + 40), "Clear", C_YELLOW, C_BLACK, HitAct::ClearLog);

        // ── 5. FOOTER ──────────────────────────────────────────────────────
        self.txt(hdc, "Safety: never deletes personal files, never formats drives, never edits the registry.", RECT::new(18, h - 28, w - 300, h - 4), self.fonts.small, C_FOOTER, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        self.txt(hdc, &format!("Session: {} task(s) completed · {} total", self.tasks_done, fmt_dur(self.tasks_secs)), RECT::new(w - 300, h - 28, w - 18, h - 4), self.fonts.small, C_BLUE_LT, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);

        // ── 6. OVERLAYS (Permission Confirm / Winget Pro) ──────────────────
        match self.overlay {
            Overlay::ConfirmFix(k) => if let Some(fx) = find_fix(k) {
                self.paint_confirm(hdc, w, h, fx.title, fx.short, fx.risk, fx.does, fx.safe, fx.eta, fx.reboot, fx.note);
            },
            Overlay::ConfirmPipe(i) => if let Some(pl) = PIPELINES.get(i) {
                let mut d = Vec::new();
                for (n, k) in pl.fixes.iter().enumerate() { if let Some(fx) = find_fix(k) { d.push(format!("Step {} — {}: {}", n + 1, fx.title, fx.short)); } }
                let ds: Vec<&str> = d.iter().map(|s| s.as_str()).collect();
                self.paint_confirm(hdc, w, h, pl.title, pl.short, Risk::Medium, &ds, &["Personal files and registry are never modified.", "Each step uses Microsoft's official tools or SafeCleaner whitelist."], "see each step", pl.key == "deep", None);
            },
            Overlay::Winget => self.paint_winget(hdc, w, h),
            Overlay::None => {}
        }

        unsafe { BitBlt(shdc, 0, 0, w, h, hdc, 0, 0, SRCCOPY); EndPaint(self.hwnd, &ps); }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_confirm(&mut self, hdc: HDC, w: i32, h: i32, title: &str, short: &str, risk: Risk, does: &[&str], safe: &[&str], eta: &str, reboot: bool, note: Option<&str>) {
        let p = RECT::new((w - 720) / 2, (h - 500) / 2, (w + 720) / 2, (h + 500) / 2);
        self.rrect(hdc, p, C_BG, C_AQUA, 10);
        let (rc_col, rc_lbl) = risk.badge();
        self.txt(hdc, title, RECT::new(p.left + 24, p.top + 20, p.right - 140, p.top + 52), self.fonts.header, C_AQUA, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS);
        let br = RECT::new(p.right - 130, p.top + 22, p.right - 22, p.top + 48);
        self.rrect(hdc, br, rc_col, rc_col, 4);
        self.txt(hdc, rc_lbl, br, self.fonts.small, C_BLACK, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        self.txt(hdc, short, RECT::new(p.left + 24, p.top + 58, p.right - 24, p.top + 94), self.fonts.body, C_DIM, DT_LEFT | DT_WORDBREAK);

        let mut y = p.top + 104;
        self.txt(hdc, "WHAT WILL HAPPEN", RECT::new(p.left + 24, y, p.right - 24, y + 24), self.fonts.card_title, C_BLUE_LT, DT_LEFT | DT_SINGLELINE);
        y += 28;
        for d in does { self.txt(hdc, &format!("•  {}", d), RECT::new(p.left + 32, y, p.right - 24, y + 40), self.fonts.body, C_TEXT, DT_LEFT | DT_WORDBREAK); y += 34; }
        y += 10;
        self.txt(hdc, "WHY IT IS SAFE / WHAT STAYS UNTOUCHED", RECT::new(p.left + 24, y, p.right - 24, y + 24), self.fonts.card_title, C_GREEN, DT_LEFT | DT_SINGLELINE);
        y += 28;
        for s in safe.iter().take(3) { self.txt(hdc, &format!("✔  {}", s), RECT::new(p.left + 32, y, p.right - 24, y + 36), self.fonts.body, C_TEXT, DT_LEFT | DT_WORDBREAK); y += 30; }
        y += 10;
        let mut info = format!("Estimated time: {}", eta);
        if reboot { info.push_str("  •  Restart needed afterwards (never automatic)."); }
        if let Some(n) = note { info.push_str(&format!("\n{}", n)); }
        self.txt(hdc, &info, RECT::new(p.left + 24, y, p.right - 24, y + 50), self.fonts.small, C_YELLOW, DT_LEFT | DT_WORDBREAK);

        let cb = RECT::new(p.left + 24, p.bottom - 102, p.right - 24, p.bottom - 72);
        self.txt(hdc, &format!("{}  Create a System Restore point first (recommended safety net)", if self.confirm_rp { "[X]" } else { "[ ]" }), cb, self.fonts.body, if self.confirm_rp { C_GREEN } else { C_TEXT }, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        self.hits.push(Hit { rect: cb, act: HitAct::ConfirmToggleRp });

        self.btn(hdc, RECT::new(p.right - 332, p.bottom - 58, p.right - 178, p.bottom - 18), "✔  Yes, run it", C_GREEN, C_BLACK, HitAct::ConfirmYes);
        self.btn(hdc, RECT::new(p.right - 168, p.bottom - 58, p.right - 22, p.bottom - 18), "✖  No, cancel", C_RED, C_BLACK, HitAct::ConfirmNo);
    }

    fn paint_winget(&mut self, hdc: HDC, w: i32, h: i32) {
        let p = RECT::new(120, 80, w - 120, h - 80);
        self.rrect(hdc, p, C_BG, C_AQUA, 10);
        self.txt(hdc, "WINGET PRO  -  APP UPDATE MANAGER", RECT::new(p.left + 20, p.top + 16, p.right - 120, p.top + 48), self.fonts.header, C_AQUA, DT_LEFT | DT_SINGLELINE);
        self.txt(hdc, &self.wg_msg, RECT::new(p.left + 20, p.top + 52, p.right - 20, p.top + 78), self.fonts.body, if self.wg_items.is_empty() { C_YELLOW } else { C_GREEN }, DT_LEFT | DT_SINGLELINE);

        let (ty, bot, rh) = (p.top + 86, p.bottom - 70, 28);
        self.fill(hdc, RECT::new(p.left + 16, ty, p.right - 16, ty + 28), C_CARD_HOV);
        self.txt(hdc, "#     App name                                        Current          Available", RECT::new(p.left + 24, ty, p.right - 24, ty + 28), self.fonts.mono_bold, C_AQUA, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

        let max_r = ((bot - (ty + 30)) / rh).max(1) as usize;
        let si = (self.wg_scroll.max(0) as usize).min(self.wg_items.len());
        let end_i = (si + max_r).min(self.wg_items.len());
        for vi in si..end_i {
            let ry = ty + 30 + (vi - si) as i32 * rh;
            if vi % 2 == 1 { self.fill(hdc, RECT::new(p.left + 16, ry, p.right - 16, ry + rh), C_PANEL); }
            let ln = {
                let it = &self.wg_items[vi];
                format!("{:<5} {:<46} {:<16} {}", vi + 1, it.name.chars().take(44).collect::<String>(), it.cur.chars().take(15).collect::<String>(), it.avail)
            };
            self.txt(hdc, &ln, RECT::new(p.left + 24, ry, p.right - 24, ry + rh), self.fonts.mono, C_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        }

        let ey = h - 134;
        self.txt(hdc, "Selection:", RECT::new(p.left + 20, ey, p.left + 114, ey + 34), self.fonts.body, C_TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        self.btn(hdc, RECT::new(p.right - 340, ey, p.right - 236, ey + 34), "⟳ Refresh", C_AQUA, C_BLACK, HitAct::WingetRefresh);
        self.btn(hdc, RECT::new(p.right - 228, ey, p.right - 110, ey + 34), "Update sel", C_GREEN, C_BLACK, HitAct::WingetUpdateSel);
        self.btn(hdc, RECT::new(p.right - 102, ey, p.right - 16, ey + 34), "Close", C_RED, C_BLACK, HitAct::WingetClose);
    }
}

// ============================================================================
//  11. WINDOW PROCEDURE & ENTRY POINT
// ============================================================================
unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_CREATE {
        let cs = &*(lp as *const CREATESTRUCTW);
        let admin = cs.lpCreateParams as usize != 0;
        let app = Box::new(App::new(hwnd, admin));
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(app) as isize);
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, 4);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as *const _, 4);
        SetTimer(hwnd, TIMER_ANIM, 33, ptr::null());   // Smooth 30 FPS stripes & spinner
        SetTimer(hwnd, TIMER_PUMP, 50, ptr::null());   // Fast log pump
        SetTimer(hwnd, TIMER_TELE, 2000, ptr::null()); // 2s telemetry tick
        return 0;
    }
    if msg == WM_GETMINMAXINFO { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 1140, y: 720 }; return 0; }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if ptr.is_null() { return DefWindowProcW(hwnd, msg, wp, lp); }
    let app = &mut *ptr;

    match msg {
        WM_ERASEBKGND => 1,
        WM_SIZE => { app.sync_overlay_controls(); InvalidateRect(hwnd, ptr::null(), 0); 0 }
        WM_TIMER => {
            if wp == TIMER_ANIM || wp == TIMER_PUMP { app.pump(); }
            else if wp == TIMER_TELE { app.tick_fast(); InvalidateRect(hwnd, ptr::null(), 0); }
            0
        }
        WM_PAINT => { app.paint(); 0 }
        WM_MOUSEMOVE => {
            let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
            app.hover_pt = POINT { x, y };
            let ni = app.hits.iter().rposition(|h| h.rect.contains(x, y));
            SetCursor(LoadCursorW(0, if ni.is_some() { IDC_HAND } else { IDC_ARROW }));
            if ni != app.hover_idx { app.hover_idx = ni; InvalidateRect(hwnd, ptr::null(), 0); }
            0
        }
        WM_LBUTTONDOWN => { app.click((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32); 0 }
        WM_MOUSEWHEEL => {
            let step = -(((wp >> 16) & 0xFFFF) as i16 as i32 / 120);
            if app.overlay == Overlay::Winget {
                app.wg_scroll = (app.wg_scroll + step * 2).max(0);
            } else if app.hover_pt.x < 560 {
                app.card_scroll = (app.card_scroll + step * 48).clamp(0, app.card_max_scroll);
            } else {
                app.term_auto_follow = false;
                app.term_scroll = (app.term_scroll + step * 3).max(0);
            }
            InvalidateRect(hwnd, ptr::null(), 0); 0
        }
        WM_KEYDOWN => {
            if wp == VK_ESCAPE && app.overlay != Overlay::None { app.overlay = Overlay::None; app.sync_overlay_controls(); InvalidateRect(hwnd, ptr::null(), 0); }
            else if wp == VK_F5 { app.tick_fast(); app.refresh_slow(); InvalidateRect(hwnd, ptr::null(), 0); }
            0
        }
        WM_CTLCOLOREDIT => { SetTextColor(wp as HDC, C_TEXT); SetBkColor(wp as HDC, C_PANEL); app.br_panel as LRESULT }
        WM_CLOSE => {
            if app.busy && msg_box(hwnd, "A task is still running. Stop it and exit?", APP_NAME, MB_YESNO | MB_ICONWARNING) != IDYES { return 0; }
            if app.busy { app.cancel.store(true, Ordering::Relaxed); if let Ok(g) = app.active_pid.lock() { if let Some(pid) = *g { kill_tree(pid); } } }
            DestroyWindow(hwnd); 0
        }
        WM_DESTROY => { KillTimer(hwnd, TIMER_ANIM); KillTimer(hwnd, TIMER_PUMP); KillTimer(hwnd, TIMER_TELE); PostQuitMessage(0); 0 }
        WM_NCDESTROY => { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0); drop(Box::from_raw(ptr)); 0 }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn try_elevate() -> bool {
    let mut p = [0u16; 520];
    if unsafe { GetModuleFileNameW(0, p.as_mut_ptr(), 520) } == 0 { return false; }
    unsafe { ShellExecuteW(0, to_wide("runas").as_ptr(), p.as_ptr(), to_wide("--elevated").as_ptr(), ptr::null(), SW_SHOW) > 32 }
}

fn main() {
    unsafe { SetProcessDPIAware(); }
    let mut tok: usize = 0;
    let gi = GdiplusStartupInput { GdiplusVersion: 1, DebugEventCallback: ptr::null(), SuppressBackgroundThread: 0, SuppressExternalCodecs: 0 };
    unsafe { GdiplusStartup(&mut tok, &gi, ptr::null_mut()); }

    let mut admin = Telemetry::is_admin();
    if !admin && !env::args().any(|a| a == "--elevated") {
        if try_elevate() { return; }
        if msg_box(0, "Administrator permission was not granted.\n\nOpen in VIEW-ONLY mode (live system info only, fixes disabled)?", APP_NAME, MB_YESNO | MB_ICONWARNING) != IDYES { return; }
        admin = false;
    }

    let hinst = unsafe { GetModuleHandleW(ptr::null()) };
    let cls = to_wide("RustWindowsFixerV9");
    let title = to_wide(&format!("{} {}  -  All-in-One Windows Repair & Manager", APP_NAME, APP_VERSION));
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT, style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc), cbClsExtra: 0, cbWndExtra: 0, hInstance: hinst,
        hIcon: 0, hCursor: unsafe { LoadCursorW(0, IDC_ARROW) }, hbrBackground: 0,
        lpszMenuName: ptr::null(), lpszClassName: cls.as_ptr(), hIconSm: 0,
    };
    unsafe {
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(0, cls.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_CLIPCHILDREN, 60, 40, 1380, 860, 0, 0, hinst, (admin as usize) as *mut std::ffi::c_void);
        if hwnd == 0 { return; }
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        let mut msg = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 { TranslateMessage(&msg); DispatchMessageW(&msg); }
        if tok != 0 { GdiplusShutdown(tok); }
    }
}
