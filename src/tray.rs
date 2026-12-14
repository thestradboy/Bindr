use crate::hook::HookRuntimeState;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;
use windows_sys::core::PCWSTR;
use windows_sys::Win32::Foundation::{BOOL, HINSTANCE, HMODULE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    EnumWindows, GetClassNameW, GetCursorPos, GetMessageW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindow, IsWindowVisible, LoadIconW, PostMessageW, PostQuitMessage,
    RegisterWindowMessageW, SetForegroundWindow, ShowWindow, TrackPopupMenu, TranslateMessage,
    HCURSOR, HICON, HMENU, IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MSG, SW_HIDE, SW_RESTORE,
    SW_SHOW, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_CONTEXTMENU, WM_DESTROY,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WM_USER, WNDCLASS_STYLES, WNDPROC,
    WS_OVERLAPPED,
};

const TRAY_WINDOW_CLASS: &str = "BindrTrayMsgWindow";
const TRAY_TOOLTIP: &str = "Bindr — Keyboard Remapper & Language Swap";
const TRAY_ICON_ID: u32 = 1;
const WM_TRAYICON: u32 = WM_USER + 0xB1;

const MENU_ID_OPEN: usize = 1001;
const MENU_ID_TOGGLE_PAUSE: usize = 1002;
const MENU_ID_TOGGLE_LANG: usize = 1003;
const MENU_ID_QUIT: usize = 1004;

static TRAY_RUNTIME: OnceLock<Arc<HookRuntimeState>> = OnceLock::new();
static TRAY_MSG_HWND: AtomicIsize = AtomicIsize::new(0);
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static WM_TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

/// ABI-exact Win32 `WNDCLASSEXW` layout (`windows-sys` 0.59 gates `WNDCLASSEXW` and
/// `RegisterClassExW` behind `Win32_Graphics_Gdi` solely for the `HBRUSH` pointer alias).
#[repr(C)]
#[derive(Clone, Copy)]
struct WndClassExW {
    cb_size: u32,
    style: WNDCLASS_STYLES,
    lpfn_wnd_proc: WNDPROC,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: HINSTANCE,
    h_icon: HICON,
    h_cursor: HCURSOR,
    hbr_background: *mut c_void,
    lpsz_menu_name: PCWSTR,
    lpsz_class_name: PCWSTR,
    h_icon_sm: HICON,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WndClassExW) -> u16;
}

/// Spawns the background Win32 system tray icon and message pump thread.
pub fn start_system_tray(runtime: Arc<HookRuntimeState>) {
    if TRAY_RUNTIME.set(runtime).is_err() {
        return;
    }

    thread::Builder::new()
        .name("bindr-system-tray".to_string())
        .spawn(run_tray_thread)
        .ok();
}

/// Hides the main Bindr application window to the system tray.
pub fn hide_main_window_to_tray(runtime: &HookRuntimeState) -> bool {
    let Some(hwnd) = find_main_window() else {
        return false;
    };
    runtime.window_hidden_to_tray.store(true, Ordering::Relaxed);
    // SAFETY: `hwnd` was validated as a live top-level window belonging to this process.
    unsafe {
        ShowWindow(hwnd, SW_HIDE);
    }
    true
}

/// Restores and foregrounds the main Bindr application window from the system tray.
pub fn restore_main_window_from_tray(runtime: &HookRuntimeState) -> bool {
    runtime
        .window_hidden_to_tray
        .store(false, Ordering::Relaxed);
    runtime
        .tray_restore_requested
        .store(true, Ordering::Relaxed);
    runtime.request_ui_repaint();

    let Some(hwnd) = find_main_window() else {
        return false;
    };
    // SAFETY: `hwnd` was validated as a live top-level window belonging to this process.
    unsafe {
        ShowWindow(hwnd, SW_SHOW);
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
    }
    true
}

/// Removes the Bindr icon from the Windows notification area if active.
pub fn remove_system_tray_icon() {
    let raw = TRAY_MSG_HWND.load(Ordering::Relaxed);
    if raw == 0 {
        return;
    }
    delete_tray_icon(raw as HWND);
}

fn run_tray_thread() {
    let class_wide = encode_wide_nul(TRAY_WINDOW_CLASS);
    let empty_title = [0u16];
    let taskbar_created_wide = encode_wide_nul("TaskbarCreated");

    // SAFETY: Standard Win32 window class registration, hidden window creation, tray icon
    // registration, and thread-local message loop on the dedicated tray thread.
    unsafe {
        let hmod: HMODULE = GetModuleHandleW(std::ptr::null());
        let taskbar_msg = RegisterWindowMessageW(taskbar_created_wide.as_ptr());
        WM_TASKBAR_CREATED.store(taskbar_msg, Ordering::Relaxed);

        let hicon = load_tray_icon(hmod);

        let wc = WndClassExW {
            cb_size: std::mem::size_of::<WndClassExW>() as u32,
            style: 0,
            lpfn_wnd_proc: Some(tray_wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: hmod,
            h_icon: hicon,
            h_cursor: std::ptr::null_mut(),
            hbr_background: std::ptr::null_mut(),
            lpsz_menu_name: std::ptr::null(),
            lpsz_class_name: class_wide.as_ptr(),
            h_icon_sm: hicon,
        };

        if RegisterClassExW(&wc) == 0 {
            return;
        }

        let hwnd = CreateWindowExW(
            0,
            class_wide.as_ptr(),
            empty_title.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hmod,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }

        TRAY_MSG_HWND.store(hwnd as isize, Ordering::Relaxed);
        add_tray_icon(hwnd, hicon);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        delete_tray_icon(hwnd);
        TRAY_MSG_HWND.store(0, Ordering::Relaxed);
    }
}

fn load_tray_icon(hmod: HMODULE) -> HICON {
    // SAFETY: `1usize as PCWSTR` is `MAKEINTRESOURCEW(1)` referencing embedded `bindr.ico`,
    // falling back to the system `IDI_APPLICATION` icon if absent.
    unsafe {
        let icon = LoadIconW(hmod, 1usize as PCWSTR);
        if !icon.is_null() {
            icon
        } else {
            LoadIconW(std::ptr::null_mut(), IDI_APPLICATION)
        }
    }
}

fn add_tray_icon(hwnd: HWND, hicon: HICON) {
    // SAFETY: `NOTIFYICONDATAW` is a C POD struct zero-initialized before setting valid fields.
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_ICON_ID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAYICON;
        nid.hIcon = hicon;

        let mut tip = [0u16; 128];
        for (slot, unit) in tip.iter_mut().take(127).zip(TRAY_TOOLTIP.encode_utf16()) {
            *slot = unit;
        }
        nid.szTip = tip;

        Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn delete_tray_icon(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    // SAFETY: `NOTIFYICONDATAW` is zero-initialized and populated with the registered HWND and ID.
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_ICON_ID;
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAYICON => {
            if let Some(runtime) = TRAY_RUNTIME.get() {
                let event = l_param as u32;
                match event {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                        restore_main_window_from_tray(runtime);
                    }
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        show_tray_context_menu(hwnd, runtime);
                    }
                    _ => {}
                }
            }
            0
        }
        WM_DESTROY => {
            delete_tray_icon(hwnd);
            TRAY_MSG_HWND.store(0, Ordering::Relaxed);
            // SAFETY: Posts `WM_QUIT` to the tray message loop thread owning `hwnd`.
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => {
            let taskbar_msg = WM_TASKBAR_CREATED.load(Ordering::Relaxed);
            if taskbar_msg != 0 && msg == taskbar_msg {
                // SAFETY: Re-registers the tray icon when Explorer restarts.
                let hmod = unsafe { GetModuleHandleW(std::ptr::null()) };
                let hicon = load_tray_icon(hmod);
                add_tray_icon(hwnd, hicon);
                return 0;
            }
            // SAFETY: Delegates unhandled window messages to the default Win32 procedure.
            unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
        }
    }
}

fn show_tray_context_menu(hwnd: HWND, runtime: &HookRuntimeState) {
    let is_paused_or_panic = runtime.paused_by_user.load(Ordering::Relaxed)
        || runtime.panic_triggered.load(Ordering::Relaxed);
    let lang_active = runtime.language_swap_active.load(Ordering::Relaxed);

    let open_label = encode_wide_nul("Open Bindr");
    let pause_label = if is_paused_or_panic {
        encode_wide_nul("Resume Engine")
    } else {
        encode_wide_nul("Pause Engine")
    };
    let lang_label = if lang_active {
        encode_wide_nul("Turn Off Language Swap")
    } else {
        encode_wide_nul("Turn On Language Swap")
    };
    let quit_label = encode_wide_nul("Quit Bindr");

    // SAFETY: Creates a temporary Win32 popup menu, tracks selection synchronously on the tray
    // window thread, posts `WM_NULL` to dismiss cleanly, and destroys the menu handle.
    let cmd = unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);

        let menu: HMENU = CreatePopupMenu();
        if menu.is_null() {
            return;
        }

        AppendMenuW(menu, MF_STRING, MENU_ID_OPEN, open_label.as_ptr());
        AppendMenuW(menu, MF_STRING, MENU_ID_TOGGLE_PAUSE, pause_label.as_ptr());
        AppendMenuW(menu, MF_STRING, MENU_ID_TOGGLE_LANG, lang_label.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(menu, MF_STRING, MENU_ID_QUIT, quit_label.as_ptr());

        SetForegroundWindow(hwnd);
        let selected = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        selected as usize
    };

    match cmd {
        MENU_ID_OPEN => {
            restore_main_window_from_tray(runtime);
        }
        MENU_ID_TOGGLE_PAUSE => {
            if runtime.panic_triggered.load(Ordering::Relaxed) {
                runtime.clear_panic();
            } else {
                let now_paused = !runtime.paused_by_user.load(Ordering::Relaxed);
                runtime.paused_by_user.store(now_paused, Ordering::Relaxed);
                if now_paused {
                    runtime.release_active_remaps();
                }
                runtime.request_ui_repaint();
            }
        }
        MENU_ID_TOGGLE_LANG => {
            let prev = runtime.language_swap_active.load(Ordering::Relaxed);
            runtime
                .language_swap_active
                .store(!prev, Ordering::Relaxed);
            runtime.request_ui_repaint();
        }
        MENU_ID_QUIT => {
            remove_system_tray_icon();
            runtime.release_active_remaps();
            std::process::exit(0);
        }
        _ => {}
    }
}

struct WindowSearch {
    target_pid: u32,
    tray_raw: isize,
    best_match: isize,
    fallback_visible: isize,
}

fn find_main_window() -> Option<HWND> {
    let tray_raw = TRAY_MSG_HWND.load(Ordering::Relaxed);
    let cached = MAIN_HWND.load(Ordering::Relaxed);
    if cached != 0 && cached != tray_raw {
        let hwnd = cached as HWND;
        // SAFETY: `IsWindow` safely validates any candidate `HWND` value.
        if unsafe { IsWindow(hwnd) } != 0 {
            return Some(hwnd);
        }
        MAIN_HWND.store(0, Ordering::Relaxed);
    }

    // SAFETY: `GetCurrentProcessId` has no preconditions, and `search` lives on the stack
    // throughout the synchronous `EnumWindows` traversal.
    let found_raw = unsafe {
        let mut search = WindowSearch {
            target_pid: GetCurrentProcessId(),
            tray_raw,
            best_match: 0,
            fallback_visible: 0,
        };
        EnumWindows(
            Some(enum_windows_proc),
            (&mut search as *mut WindowSearch) as LPARAM,
        );
        if search.best_match != 0 {
            search.best_match
        } else {
            search.fallback_visible
        }
    };

    if found_raw != 0 {
        MAIN_HWND.store(found_raw, Ordering::Relaxed);
        Some(found_raw as HWND)
    } else {
        None
    }
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, l_param: LPARAM) -> BOOL {
    if hwnd.is_null() || l_param == 0 {
        return 1;
    }

    // SAFETY: `l_param` points to the caller's stack-allocated `WindowSearch`.
    let search = unsafe { &mut *(l_param as *mut WindowSearch) };
    if (hwnd as isize) == search.tray_raw {
        return 1;
    }

    let mut pid: u32 = 0;
    // SAFETY: `hwnd` is enumerated by Win32 and `pid` is a valid stack out-pointer.
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    if pid != search.target_pid {
        return 1;
    }

    let mut class_buf = [0u16; 128];
    // SAFETY: `class_buf` is a writable UTF-16 buffer of length `class_buf.len()`.
    let class_len =
        unsafe { GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32) };
    if class_len > 0 {
        let class_name = String::from_utf16_lossy(&class_buf[..class_len as usize]);
        if class_name == TRAY_WINDOW_CLASS
            || class_name == "IME"
            || class_name == "MSCTFIME UI"
        {
            return 1;
        }
    }

    // SAFETY: `hwnd` is an enumerated top-level window handle.
    let visible = unsafe { IsWindowVisible(hwnd) } != 0;

    let mut title_buf = [0u16; 256];
    // SAFETY: `title_buf` is a writable UTF-16 buffer of length `title_buf.len()`.
    let title_len =
        unsafe { GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32) };
    if title_len > 0 {
        let title = String::from_utf16_lossy(&title_buf[..title_len as usize]);
        if title.contains("Bindr") {
            search.best_match = hwnd as isize;
            if visible {
                return 0;
            }
            return 1;
        }
    }

    if visible && search.fallback_visible == 0 {
        search.fallback_visible = hwnd as isize;
    }

    1
}

fn encode_wide_nul(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
