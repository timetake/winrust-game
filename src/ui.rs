//! The full-screen library window: a grid of game tiles, driven by keyboard or controller, drawn with plain GDI into
//! one back buffer per frame. Nothing animates, so it repaints only on input or once a minute for the clock.
use crate::{covers::Covers, mode::GameMode, pad, scan::w};
use std::{
    cell::RefCell,
    collections::HashMap,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
};
use winrust_game::{
    library::{self, Game, Source},
    menu::{self, Item},
    nav::{self, Dir, Repeat},
    quick,
    stats::{self, Play},
    watch::{Event, Watch},
};

const CLASS: &str = "WinRustGame";
const TIMER_PAD: usize = 1;
const TIMER_CLOCK: usize = 2;
const TIMER_WATCH: usize = 3;
const HOTKEY_FRONT: i32 = 1;

struct App {
    games: Vec<Game>,
    sel: usize,
    first_row: usize,
    cols: usize,
    rows_visible: usize,
    mode: GameMode,
    pad: pad::Pad,
    repeat: Repeat,
    status: String,
    start: Instant,
    covers: Covers,
    own: HashMap<String, Play>,
    /// The game started from the library and when (unix seconds), until it ends or the library comes back.
    playing: Option<(String, u64)>,
    /// Following the started game's install folder (lowercase), when it has one.
    watch: Option<(Watch, String)>,
    /// Started as the user's shell (`--shell`): no desktop behind the library.
    shell: bool,
    /// The system menu is open, with this entry selected.
    menu: Option<usize>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` on the app state; None while it is borrowed (a message sent from inside another handler).
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

/// What a handler asks for once the state is no longer borrowed (these calls send messages back to the window).
enum After {
    Nothing,
    Repaint,
    Hide,
    Front,
    Close,
}

pub fn run(shell: bool) {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), windows_sys::Win32::System::Com::COINIT_APARTMENTTHREADED as u32);
        let class = w(CLASS);
        let existing = FindWindowW(class.as_ptr(), std::ptr::null());
        if !existing.is_null() {
            front(existing);
            return;
        }
        APP.with(|a| {
            *a.borrow_mut() = Some(App {
                games: crate::scan::all(),
                sel: 0,
                first_row: 0,
                cols: 1,
                rows_visible: 1,
                mode: GameMode::default(),
                pad: pad::Pad::default(),
                repeat: Repeat::new(),
                status: String::new(),
                start: Instant::now(),
                covers: Covers::new(),
                own: crate::scan::own_stats(),
                playing: None,
                watch: None,
                shell,
                menu: None,
            })
        });
        let inst = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: inst,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let title = w("WinRust Game");
        CreateWindowExW(
            WS_EX_APPWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_VISIBLE,
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            inst,
            std::ptr::null(),
        );
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe fn front(h: HWND) {
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        } else {
            ShowWindow(h, SW_SHOW);
        }
    }
    winrust_common::fg::force(h);
}

fn battery() -> Option<(u8, bool)> {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut p: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    (unsafe { GetSystemPowerStatus(&mut p) } != 0).then(|| quick::battery(p.ACLineStatus, p.BatteryFlag, p.BatteryLifePercent)).flatten()
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn now_ms(a: &App) -> u64 {
    a.start.elapsed().as_millis() as u64
}

/// Starts a program without waiting (`shutdown.exe /s /t 0`).
fn run_program(exe: &str, args: &str, show: SHOW_WINDOW_CMD) {
    let (open, exe, args) = (w("open"), w(exe), w(args));
    unsafe { ShellExecuteW(std::ptr::null_mut(), open.as_ptr(), exe.as_ptr(), args.as_ptr(), std::ptr::null(), show) };
}

fn launch(g: &Game) -> bool {
    let target = w(&g.launch);
    let open = w("open");
    // A program starts in its own folder: many games read their data relative to the working directory.
    let dir = (!g.launch.contains("://")).then(|| std::path::Path::new(&g.launch).parent().map(|p| w(&p.to_string_lossy()))).flatten();
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            open.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()),
            SW_SHOWNORMAL,
        )
    };
    r as isize > 32
}

impl App {
    fn go(&mut self, d: Dir) -> After {
        let s = nav::step(self.sel, self.games.len(), self.cols, d);
        if s == self.sel {
            return After::Nothing;
        }
        self.sel = s;
        self.first_row = nav::scroll(self.first_row, self.sel, self.cols, self.rows_visible);
        After::Repaint
    }

    fn start_selected(&mut self) -> After {
        let Some(g) = self.games.get(self.sel) else {
            return After::Nothing;
        };
        if launch(g) {
            self.status = tf!("Запуск: {}", "Starting {}", ja: "{} を起動中", pt: "Iniciando {}", zh: "正在启动 {}", g.name);
            self.playing = Some((g.launch.clone(), unix_now()));
            self.watch = g.dir.as_ref().map(|d| (Watch::new(now_ms(self)), d.to_lowercase()));
            self.mode.on();
            After::Hide
        } else {
            self.status = tf!("Не удалось запустить {}", "Could not start {}", ja: "{} を起動できません", pt: "Não foi possível iniciar {}", zh: "无法启动 {}", g.name);
            After::Repaint
        }
    }

    fn rescan(&mut self) -> After {
        let name = self.games.get(self.sel).map(|g| g.name.clone());
        self.games = crate::scan::all();
        self.sel = name.and_then(|n| self.games.iter().position(|g| g.name == n)).unwrap_or(0);
        self.first_row = nav::scroll(0, self.sel, self.cols, self.rows_visible);
        self.status.clear();
        After::Repaint
    }

    fn key(&mut self, vk: u16) -> After {
        if let Some(i) = self.menu {
            return match vk {
                VK_UP => self.menu_go(i, -1),
                VK_DOWN => self.menu_go(i, 1),
                VK_LEFT => self.volume(false),
                VK_RIGHT => self.volume(true),
                VK_RETURN | VK_SPACE => self.choose(),
                VK_ESCAPE | VK_TAB => self.close_menu(),
                _ => After::Nothing,
            };
        }
        match vk {
            VK_LEFT => self.go(Dir::Left),
            VK_RIGHT => self.go(Dir::Right),
            VK_UP => self.go(Dir::Up),
            VK_DOWN => self.go(Dir::Down),
            VK_RETURN | VK_SPACE => self.start_selected(),
            VK_ESCAPE if self.shell => self.open_menu(),
            VK_ESCAPE => After::Hide,
            VK_TAB => self.open_menu(),
            VK_F5 => self.rescan(),
            _ => After::Nothing,
        }
    }

    fn tick(&mut self, active: bool) -> After {
        let now = now_ms(self);
        let p = self.pad.poll(now);
        if p.buttons & (pad::BACK | pad::START) == pad::BACK | pad::START && p.pressed & (pad::BACK | pad::START) != 0 {
            return After::Front;
        }
        if !active {
            return After::Nothing;
        }
        if let Some(i) = self.menu {
            if p.pressed & pad::A != 0 {
                return self.choose();
            }
            if p.pressed & (pad::B | pad::START) != 0 {
                return self.close_menu();
            }
            return match self.repeat.feed(p.dir, now, 400, 140) {
                Some(Dir::Up) => self.menu_go(i, -1),
                Some(Dir::Down) => self.menu_go(i, 1),
                Some(Dir::Left) => self.volume(false),
                Some(Dir::Right) => self.volume(true),
                None => After::Nothing,
            };
        }
        if p.pressed & pad::START != 0 || (self.shell && p.pressed & pad::B != 0) {
            return self.open_menu();
        }
        if p.pressed & pad::A != 0 {
            return self.start_selected();
        }
        if p.pressed & pad::B != 0 {
            return After::Hide;
        }
        if p.pressed & pad::Y != 0 {
            return self.rescan();
        }
        match self.repeat.feed(p.dir, now, 400, 110) {
            Some(d) => self.go(d),
            None => After::Nothing,
        }
    }

    fn menu_items(&self) -> Vec<Item> {
        let volume = crate::audio::get().map(|(l, m)| ((l * 100.0).round() as u8, m));
        menu::items(self.shell, crate::boot::is_on(), volume)
    }

    /// Left/right on the volume row.
    fn volume(&mut self, up: bool) -> After {
        if let Some((level, _)) = crate::audio::get()
            && matches!(self.menu.and_then(|i| self.menu_items().get(i).copied()), Some(Item::Volume(..)))
        {
            crate::audio::set(quick::volume_step(level, up));
            return After::Repaint;
        }
        After::Nothing
    }

    fn open_menu(&mut self) -> After {
        self.menu = Some(0);
        After::Repaint
    }

    fn close_menu(&mut self) -> After {
        self.menu = None;
        After::Repaint
    }

    fn menu_go(&mut self, i: usize, d: isize) -> After {
        let n = self.menu_items().len();
        self.menu = Some((i as isize + d).clamp(0, n as isize - 1) as usize);
        After::Repaint
    }

    fn choose(&mut self) -> After {
        let Some(item) = self.menu.and_then(|i| self.menu_items().get(i).copied()) else {
            return After::Nothing;
        };
        let shutdown = |a: &str| {
            run_program("shutdown.exe", &format!("{a} /t 0"), SW_HIDE);
            After::Nothing
        };
        match item {
            Item::Volume(_, muted) => {
                crate::audio::set_mute(!muted);
                After::Repaint
            }
            Item::Desktop => {
                self.menu = None;
                // Explorer started while no taskbar exists becomes the shell (and runs the startup programs)
                if unsafe { FindWindowW(w("Shell_TrayWnd").as_ptr(), std::ptr::null()) }.is_null() {
                    run_program(r"C:\Windows\explorer.exe", "", SW_SHOWNORMAL);
                }
                After::Hide
            }
            Item::Boot(on) => {
                if !crate::boot::set(!on) {
                    self.status = t!("Не удалось изменить", "Could not change it", zh: "没能修改").into();
                }
                After::Repaint
            }
            Item::Restart => shutdown("/r"),
            Item::Shutdown => shutdown("/s"),
            Item::SignOut => shutdown("/l"),
            Item::Close => After::Close,
        }
    }

    /// Every 2 s while a game is followed: when its last process is gone the session is over and the library returns.
    fn watch_tick(&mut self) -> After {
        let now = now_ms(self);
        let Some((w, dir)) = &mut self.watch else {
            return After::Nothing;
        };
        match w.feed(crate::procs::any_in(dir), now) {
            Event::None => After::Nothing,
            Event::GaveUp => {
                self.watch = None; // the session then ends when the library is opened again
                After::Nothing
            }
            Event::Ended => {
                self.end_session();
                After::Front
            }
        }
    }

    /// Back in front: unless the game still runs, the session ends.
    fn activated(&mut self) -> After {
        if let Some((w, _)) = &self.watch
            && w.running()
        {
            if let Some(g) = self.playing.as_ref().and_then(|(l, _)| self.games.iter().find(|g| &g.launch == l)) {
                self.status = tf!("{} ещё запущена", "{} is still running", ja: "{} は実行中です", pt: "{} ainda está em execução", zh: "{} 仍在运行", g.name);
            }
            return After::Repaint;
        }
        self.end_session();
        After::Repaint
    }

    /// Game mode off, the session counted, the game moved to the front of the list.
    fn end_session(&mut self) {
        self.watch = None;
        if self.mode.is_on() {
            self.mode.off();
            self.status.clear();
        }
        if let Some((launch, start)) = self.playing.take()
            && let Some(i) = self.games.iter().position(|g| g.launch == launch)
        {
            stats::record(&mut self.own, &mut self.games[i], start, unix_now());
            crate::scan::save_stats(&self.own);
            library::order(&mut self.games);
            self.sel = self.games.iter().position(|g| g.launch == launch).unwrap_or(0);
            self.first_row = nav::scroll(0, self.sel, self.cols, self.rows_visible);
        }
    }
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let after = match msg {
            WM_CREATE => {
                SetTimer(h, TIMER_PAD, 16, None);
                SetTimer(h, TIMER_CLOCK, 30_000, None);
                SetTimer(h, TIMER_WATCH, 2_000, None);
                RegisterHotKey(h, HOTKEY_FRONT, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'G' as u32);
                return 0;
            }
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(h, &mut ps);
                let mut rc: RECT = std::mem::zeroed();
                GetClientRect(h, &mut rc);
                let (cw, ch) = (rc.right, rc.bottom);
                let mem = CreateCompatibleDC(dc);
                let bmp = CreateCompatibleBitmap(dc, cw, ch);
                let old = SelectObject(mem, bmp);
                with(|a| {
                    let view = View {
                        games: &a.games,
                        sel: a.sel,
                        first_row: a.first_row,
                        status: &a.status,
                        game_mode: a.mode.is_on(),
                        clock: clock(),
                        now: unix_now(),
                        shell: a.shell,
                        menu: a.menu.map(|i| (a.menu_items(), i)),
                        battery: battery(),
                    };
                    let (cols, rows) = paint(mem, cw, ch, &view, &mut a.covers);
                    a.cols = cols;
                    a.rows_visible = rows;
                    let fr = nav::scroll(a.first_row, a.sel, cols, rows);
                    if fr != a.first_row {
                        a.first_row = fr; // window size changed: next frame shows the selection
                        InvalidateRect(h, std::ptr::null(), 0);
                    }
                });
                BitBlt(dc, 0, 0, cw, ch, mem, 0, 0, SRCCOPY);
                SelectObject(mem, old);
                DeleteObject(bmp);
                DeleteDC(mem);
                EndPaint(h, &ps);
                return 0;
            }
            WM_KEYDOWN => with(|a| a.key(wp as u16)).unwrap_or(After::Nothing),
            WM_TIMER if wp == TIMER_PAD => {
                let active = GetForegroundWindow() == h;
                with(|a| a.tick(active)).unwrap_or(After::Nothing)
            }
            WM_TIMER if wp == TIMER_CLOCK => After::Repaint,
            WM_TIMER if wp == TIMER_WATCH => with(App::watch_tick).unwrap_or(After::Nothing),
            WM_HOTKEY if wp as i32 == HOTKEY_FRONT => After::Front,
            WM_ACTIVATE => {
                let on = (wp & 0xffff) as u32 != WA_INACTIVE;
                // the controller is polled fast only while the library is in front
                SetTimer(h, TIMER_PAD, if on { 16 } else { 100 }, None);
                if on { with(App::activated).unwrap_or(After::Nothing) } else { After::Nothing }
            }
            WM_DISPLAYCHANGE => {
                SetWindowPos(h, std::ptr::null_mut(), 0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN), SWP_NOZORDER);
                After::Repaint
            }
            WM_DESTROY => {
                with(|a| a.mode.off());
                PostQuitMessage(0);
                return 0;
            }
            m if m == winrust_common::style::msg() => After::Repaint, // WinRust language or style switched
            _ => return DefWindowProcW(h, msg, wp, lp),
        };
        match after {
            After::Nothing => {}
            After::Repaint => {
                InvalidateRect(h, std::ptr::null(), 0);
            }
            After::Hide => {
                InvalidateRect(h, std::ptr::null(), 0);
                ShowWindow(h, SW_MINIMIZE);
            }
            After::Front => front(h),
            After::Close => {
                DestroyWindow(h);
            }
        }
        0
    }
}

fn clock() -> String {
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    format!("{:02}:{:02}", t.wHour, t.wMinute)
}

pub struct View<'a> {
    pub games: &'a [Game],
    pub sel: usize,
    pub first_row: usize,
    pub status: &'a str,
    pub game_mode: bool,
    pub clock: String,
    pub now: u64,
    pub shell: bool,
    pub menu: Option<(Vec<Item>, usize)>,
    /// (percent, charging) on a machine with a battery.
    pub battery: Option<(u8, bool)>,
}

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

const BG: COLORREF = rgb(14, 16, 22);
const BAND: COLORREF = rgb(22, 25, 34);
const TEXT: COLORREF = rgb(236, 238, 244);
const DIM: COLORREF = rgb(140, 146, 160);
const ACCENT: COLORREF = rgb(64, 156, 255);
const GREEN: COLORREF = rgb(70, 190, 120);
const TILES: [COLORREF; 8] = [
    rgb(52, 62, 96),
    rgb(84, 48, 72),
    rgb(40, 82, 84),
    rgb(92, 66, 40),
    rgb(56, 80, 52),
    rgb(70, 56, 104),
    rgb(96, 50, 50),
    rgb(46, 66, 110),
];

fn tile_color(name: &str) -> COLORREF {
    let h = name.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
    TILES[h as usize % TILES.len()]
}

struct Gdi {
    dc: HDC,
}

impl Gdi {
    fn fill(&self, x: i32, y: i32, w: i32, h: i32, c: COLORREF) {
        unsafe {
            let b = CreateSolidBrush(c);
            FillRect(self.dc, &RECT { left: x, top: y, right: x + w, bottom: y + h }, b);
            DeleteObject(b);
        }
    }

    fn round(&self, rc: RECT, r: i32, fill: COLORREF, border: Option<(COLORREF, i32)>) {
        unsafe {
            let b = CreateSolidBrush(fill);
            let p = match border {
                Some((c, width)) => CreatePen(PS_SOLID, width, c),
                None => CreatePen(PS_NULL, 0, 0),
            };
            let (ob, op) = (SelectObject(self.dc, b), SelectObject(self.dc, p));
            RoundRect(self.dc, rc.left, rc.top, rc.right, rc.bottom, r, r);
            SelectObject(self.dc, ob);
            SelectObject(self.dc, op);
            DeleteObject(b);
            DeleteObject(p);
        }
    }

    /// A bitmap of exactly `rc`'s size, with rounded corners.
    fn picture(&self, bmp: HBITMAP, rc: RECT, r: i32) {
        unsafe {
            let src = CreateCompatibleDC(self.dc);
            let old = SelectObject(src, bmp);
            let rgn = CreateRoundRectRgn(rc.left, rc.top, rc.right + 1, rc.bottom + 1, r, r);
            SelectClipRgn(self.dc, rgn);
            BitBlt(self.dc, rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top, src, 0, 0, SRCCOPY);
            SelectClipRgn(self.dc, std::ptr::null_mut());
            DeleteObject(rgn);
            SelectObject(src, old);
            DeleteDC(src);
        }
    }

    fn outline(&self, rc: RECT, r: i32, c: COLORREF, width: i32) {
        unsafe {
            let p = CreatePen(PS_SOLID, width, c);
            let (ob, op) = (SelectObject(self.dc, GetStockObject(NULL_BRUSH)), SelectObject(self.dc, p));
            RoundRect(self.dc, rc.left, rc.top, rc.right, rc.bottom, r, r);
            SelectObject(self.dc, ob);
            SelectObject(self.dc, op);
            DeleteObject(p);
        }
    }

    fn text(&self, s: &str, rc: RECT, size: i32, bold: bool, color: COLORREF, fmt: DRAW_TEXT_FORMAT) {
        unsafe {
            // Segoe UI draws CJK through font linking, with narrow punctuation: use the language's own UI font there
            let face = w(match winrust_common::lang() {
                winrust_common::Lang::Zh => "Microsoft YaHei UI",
                winrust_common::Lang::Ja => "Yu Gothic UI",
                _ => "Segoe UI",
            });
            let f = CreateFontW(
                -size,
                0,
                0,
                0,
                if bold { 700 } else { 400 },
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_DONTCARE) as u32,
                face.as_ptr(),
            );
            let of = SelectObject(self.dc, f);
            SetBkMode(self.dc, TRANSPARENT as _);
            SetTextColor(self.dc, color);
            let mut rc = rc;
            let t: Vec<u16> = s.encode_utf16().collect();
            DrawTextW(self.dc, t.as_ptr(), t.len() as i32, &mut rc, fmt | DT_NOPREFIX);
            SelectObject(self.dc, of);
            DeleteObject(f);
        }
    }
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

/// Draws one frame; returns the grid's (columns, visible rows) for navigation.
/// "3 hours ago · 12.5 h played" for the bottom bar; empty for a game never played.
fn history(g: &Game, now: u64) -> String {
    if g.last_played == 0 {
        return String::new();
    }
    let ago = now.saturating_sub(g.last_played);
    let when = match ago {
        0..3600 => t!("только что", "just now", zh: "刚刚").to_owned(),
        3600..86400 => tf!("{} ч назад", "{} h ago", ja: "{} 時間前", pt: "há {} h", zh: "{} 小时前", ago / 3600),
        _ => tf!("{} дн. назад", "{} d ago", ja: "{} 日前", pt: "há {} d", zh: "{} 天前", ago / 86400),
    };
    let played = match g.minutes {
        0 => String::new(),
        m @ 1..60 => {
            tf!("  ·  {} мин", "  ·  {} min played", ja: "  ·  {} 分プレイ", pt: "  ·  {} min jogados", zh: "  ·  玩了 {} 分钟", m)
        }
        m => {
            tf!("  ·  {:.1} ч", "  ·  {:.1} h played", ja: "  ·  {:.1} 時間プレイ", pt: "  ·  {:.1} h jogadas", zh: "  ·  玩了 {:.1} 小时", m as f32 / 60.0)
        }
    };
    tf!("  ·  {}{}", "  ·  {}{}", ja: "  ·  {}{}", pt: "  ·  {}{}", zh: "  ·  上次 {}{}", when, played)
}

pub fn paint(dc: HDC, w: i32, h: i32, v: &View, covers: &mut Covers) -> (usize, usize) {
    let g = Gdi { dc };
    let s = |px: i32| (px as i64 * h as i64 / 1080).max(1) as i32;
    g.fill(0, 0, w, h, BG);
    g.fill(0, 0, w, s(112), BAND);
    let mx = s(64);
    g.text("WinRust Game", rect(mx, s(30), w / 2, s(56)), s(40), true, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    g.text(&v.clock, rect(w / 2, s(30), w / 2 - mx, s(56)), s(36), false, TEXT, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
    // right to left after the clock: battery, game mode
    let mut right = w - mx - s(130);
    if let Some((pct, charging)) = v.battery {
        let label = if charging { format!("{pct}% ⚡") } else { format!("{pct}%") };
        right -= s(110);
        g.text(
            &label,
            rect(right, s(30), s(100), s(56)),
            s(26),
            false,
            if pct <= 15 && !charging { rgb(240, 100, 90) } else { DIM },
            DT_RIGHT | DT_SINGLELINE | DT_VCENTER,
        );
    }
    if v.game_mode {
        let label = t!("Игровой режим", "Game mode", zh: "游戏模式");
        right -= s(220);
        g.round(rect(right, s(40), s(200), s(38)), s(38), GREEN, None);
        g.text(label, rect(right, s(40), s(200), s(38)), s(22), true, BG, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    }

    // the bottom bar: the selected game (or a status line) and the controls
    let bar = h - s(84);
    g.fill(0, bar, w, h - bar, BAND);
    let left = if !v.status.is_empty() {
        v.status.to_owned()
    } else {
        v.games.get(v.sel).map_or(String::new(), |g| format!("{}  ·  {}{}", g.name, g.source.label(), history(g, v.now)))
    };
    g.text(&left, rect(mx, bar, w * 3 / 5 - mx, h - bar), s(26), true, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    let hints = match (v.menu.is_some(), v.shell) {
        (true, _) => t!("A Выбрать   B Назад", "A Select   B Back", zh: "A 选择   B 返回"),
        (false, true) => t!("A Играть   B Меню   Y Обновить", "A Play   B Menu   Y Refresh", zh: "A 开始游戏   B 菜单   Y 刷新"),
        (false, false) => t!(
            "A Играть   B Свернуть   Start Меню   Ctrl+Alt+G Вернуться",
            "A Play   B Hide   Start Menu   Ctrl+Alt+G Back",
            zh: "A 开始游戏   B 收起   Start 菜单   Ctrl+Alt+G 回来"
        ),
    };
    g.text(hints, rect(w * 3 / 5, bar, w * 2 / 5 - mx, h - bar), s(22), false, DIM, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);

    let (top, bottom) = (s(160), bar - s(40));
    if v.games.is_empty() {
        let msg = t!("Игры не найдены", "No games found", zh: "没有找到游戏");
        g.text(msg, rect(0, top + s(200), w, s(60)), s(40), true, TEXT, DT_CENTER | DT_SINGLELINE);
        let hint = tf!(
            "Steam, Epic и GOG ищутся сами. Свои игры: строка «Название | путь.exe» в {}",
            "Steam, Epic and GOG are found by themselves. Add others as \"Name | path.exe\" lines in {}",
            ja: "Steam、Epic、GOG は自動で見つかります。他のゲームは {} に「名前 | パス.exe」で追加",
            pt: "Steam, Epic e GOG são encontrados sozinhos. Outros: linhas \"Nome | caminho.exe\" em {}",
            zh: "Steam、Epic 和 GOG 会自动找到。其他游戏可在 {} 里按「名称 | 路径.exe」一行一个添加",
            crate::scan::manual_file().display()
        );
        g.text(&hint, rect(mx * 2, top + s(280), w - mx * 4, s(120)), s(24), false, DIM, DT_CENTER | DT_WORDBREAK);
        return (1, 1);
    }

    let (tw, th, gap) = (s(232), s(320), s(40));
    let cols = (((w - 2 * mx + gap) / (tw + gap)).max(1)) as usize;
    let rows = (((bottom - top + gap) / (th + gap)).max(1)) as usize;
    let first = nav::scroll(v.first_row, v.sel, cols, rows);
    let x0 = (w - (cols as i32 * tw + (cols as i32 - 1) * gap)) / 2;
    let mut used = vec![];
    for (i, game) in v.games.iter().enumerate().skip(first * cols).take(cols * rows) {
        let (r, c) = ((i / cols - first) as i32, (i % cols) as i32);
        let (mut x, mut y, mut tw2, mut th2) = (x0 + c * (tw + gap), top + r * (th + gap), tw, th);
        let selected = i == v.sel;
        if selected {
            let grow = s(10);
            (x, y, tw2, th2) = (x - grow, y - grow, tw + 2 * grow, th + 2 * grow);
        }
        let cover = game.cover.as_deref().and_then(|p| {
            used.push((p.to_owned(), tw2, th2));
            covers.get(p, tw2, th2)
        });
        match cover {
            Some(bmp) => {
                g.picture(bmp, rect(x, y, tw2, th2), s(22));
                if selected {
                    g.outline(rect(x, y, tw2, th2), s(22), ACCENT, s(6));
                }
            }
            None => g.round(rect(x, y, tw2, th2), s(22), tile_color(&game.name), selected.then(|| (ACCENT, s(6)))),
        }
        // source badge
        g.round(rect(x + s(14), y + s(14), s(78), s(30)), s(14), BG, None);
        g.text(
            game.source.label(),
            rect(x + s(14), y + s(14), s(78), s(30)),
            s(17),
            true,
            if selected { ACCENT } else { DIM },
            DT_CENTER | DT_SINGLELINE | DT_VCENTER,
        );
        if cover.is_some() {
            continue; // the art carries the title; the bottom bar names the selected game
        }
        // initial, large, as a stand-in for cover art
        let initial: String = game.name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
        g.text(&initial, rect(x, y + th2 / 5, tw2, th2 / 3), s(110), true, rgb(255, 255, 255), DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        g.text(
            &game.name,
            rect(x + s(16), y + th2 - s(110), tw2 - s(32), s(96)),
            s(24),
            true,
            TEXT,
            DT_CENTER | DT_WORDBREAK | DT_END_ELLIPSIS,
        );
    }
    covers.trim(&used);
    if let Some((items, sel)) = &v.menu {
        draw_menu(&g, w, h, items, *sel, &s);
    }
    (cols, rows)
}

fn item_label(i: Item) -> String {
    let s = match i {
        Item::Volume(_, true) => return t!("Громкость: без звука", "Volume: muted", zh: "音量：静音").into(),
        Item::Volume(p, false) => {
            return tf!("Громкость: ‹ {}% ›", "Volume: ‹ {}% ›", ja: "音量: ‹ {}% ›", pt: "Volume: ‹ {}% ›", zh: "音量：‹ {}% ›", p);
        }
        Item::Desktop => t!("Рабочий стол", "Desktop", zh: "回到桌面"),
        Item::Boot(true) => t!("Запуск при входе: вкл.", "Start at sign-in: on", zh: "开机进入游戏库：开"),
        Item::Boot(false) => t!("Запуск при входе: выкл.", "Start at sign-in: off", zh: "开机进入游戏库：关"),
        Item::Restart => t!("Перезагрузка", "Restart", zh: "重启"),
        Item::Shutdown => t!("Завершение работы", "Shut down", zh: "关机"),
        Item::SignOut => t!("Выйти из системы", "Sign out", zh: "注销"),
        Item::Close => t!("Закрыть библиотеку", "Close the library", zh: "关闭游戏库"),
    };
    s.into()
}

/// The system menu: a panel in the middle, one row per entry, the selected row in the accent colour.
fn draw_menu(g: &Gdi, w: i32, h: i32, items: &[Item], sel: usize, s: &dyn Fn(i32) -> i32) {
    let (pw, row, pad) = (s(560), s(72), s(24));
    let ph = pad * 2 + s(64) + row * items.len() as i32;
    let (x, y) = ((w - pw) / 2, (h - ph) / 2);
    g.round(rect(x, y, pw, ph), s(28), BAND, Some((rgb(52, 58, 74), s(2))));
    g.text(
        t!("Меню", "Menu", zh: "菜单"),
        rect(x + pad * 2, y + pad, pw - pad * 4, s(56)),
        s(30),
        true,
        DIM,
        DT_LEFT | DT_SINGLELINE | DT_VCENTER,
    );
    for (i, &it) in items.iter().enumerate() {
        let ry = y + pad + s(64) + row * i as i32;
        if i == sel {
            g.round(rect(x + pad, ry, pw - pad * 2, row - s(8)), s(20), ACCENT, None);
        }
        g.text(
            &item_label(it),
            rect(x + pad * 2, ry, pw - pad * 4, row - s(8)),
            s(28),
            i == sel,
            TEXT,
            DT_LEFT | DT_SINGLELINE | DT_VCENTER,
        );
    }
}

/// One frame with sample games into a 32-bit BMP, without a window: CI checks the drawing with it.
pub fn render_sample(out: &str, wpx: i32, hpx: i32, with_menu: bool) -> std::io::Result<()> {
    let names = [
        ("Black Myth: Wukong", Source::Steam),
        ("黑神话：悟空", Source::Steam),
        ("Hades", Source::Epic),
        ("The Witcher 3: Wild Hunt", Source::Gog),
        ("Forza Horizon 5", Source::Steam),
        ("Minecraft", Source::Manual),
        ("ELDEN RING", Source::Steam),
        ("Hollow Knight", Source::Gog),
        ("Fortnite", Source::Epic),
        ("RetroArch", Source::Manual),
    ];
    let now = unix_now();
    let games: Vec<Game> = names
        .iter()
        .enumerate()
        .map(|(i, &(n, s))| {
            let mut g = Game::new(n.into(), s, n.into());
            g.cover = crate::scan::cover(&g, None).map(|p| p.to_string_lossy().into_owned());
            (g.last_played, g.minutes) = if i == 2 { (now - 3 * 3600, 750) } else { (0, 0) };
            g
        })
        .collect();
    let mut covers = Covers::new();
    unsafe {
        let mem = CreateCompatibleDC(std::ptr::null_mut());
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: wpx,
            biHeight: -hpx,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            return Err(std::io::Error::other("CreateDIBSection failed"));
        }
        let old = SelectObject(mem, bmp);
        let menu = with_menu.then(|| (menu::items(true, true, Some((40, false))), 0));
        let view = View {
            games: &games,
            sel: 2,
            first_row: 0,
            status: "",
            game_mode: !with_menu,
            clock: "21:30".into(),
            now,
            shell: with_menu,
            menu,
            battery: Some((76, false)),
        };
        paint(mem, wpx, hpx, &view, &mut covers);
        GdiFlush();
        let px = std::slice::from_raw_parts(bits as *const u8, (wpx * hpx * 4) as usize);
        let mut f = Vec::with_capacity(54 + px.len());
        f.extend_from_slice(b"BM");
        f.extend_from_slice(&(54 + px.len() as u32).to_le_bytes());
        f.extend_from_slice(&[0; 4]);
        f.extend_from_slice(&54u32.to_le_bytes());
        f.extend_from_slice(&40u32.to_le_bytes());
        f.extend_from_slice(&wpx.to_le_bytes());
        f.extend_from_slice(&(-hpx).to_le_bytes());
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&32u16.to_le_bytes());
        f.extend_from_slice(&[0; 24]);
        f.extend_from_slice(px);
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        std::fs::write(out, f)
    }
}
