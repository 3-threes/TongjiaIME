//! 桐家输入法 · Win11 现代白瓷浮岛自绘弹出菜单
//! - 同时服务于「右下角任务栏图标右键菜单」「悬浮工具栏菜单」与「候选窗右键菜单」
//! - 全程 WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW（绝不抢焦点）
//! - 32bpp 预乘 Alpha (PARGB) 多层物理柔影 + 14dp 精致圆角 + 1px 受光内棱 + DirectWrite 锐利绘字
//! - Per-Monitor v2 物理坐标精准锚定：任务栏四向自适应固定停靠外沿 10dp，工具栏按外框上下/左右自动对齐
//! - 110ms 轻盈淡入上浮动画 + 鼠标悬停行平滑滑移反馈（静止自动停表 0% CPU）

use crate::{argb, dp, dpf, rgb, to_wide, Theme};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
use windows::core::PCWSTR as WinPcwstr;
use windows::Win32::Foundation::RECT as WinRect;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, D2D1_DRAW_TEXT_OPTIONS_NONE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::HDC as WinHdc;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, GdiFlush, GetDC,
    GetMonitorInfoW, GetTextExtentPoint32W, MonitorFromPoint, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    DIB_RGB_COLORS, FW_NORMAL, FW_SEMIBOLD, HDC, HFONT, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::Graphics::GdiPlus::{
    FillModeAlternate, GdipAddPathArc, GdipClosePathFigure, GdipCreateBitmapFromScan0,
    GdipCreatePath, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteGraphics,
    GdipDeletePath, GdipDeletePen, GdipDisposeImage, GdipDrawArc, GdipDrawEllipse, GdipDrawLine,
    GdipDrawPath, GdipFillEllipse, GdipFillPath, GdipGetImageGraphicsContext, GdipSetPenEndCap,
    GdipSetPenLineJoin, GdipSetPenStartCap, GdipSetSmoothingMode, GpBitmap, GpBrush, GpGraphics,
    GpImage, GpPath, GpPen, GpSolidFill, LineCapRound, LineJoinRound, SmoothingModeAntiAlias,
    UnitPixel,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE, VK_LBUTTON,
    VK_RBUTTON,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, FindWindowW, GetCursorPos, GetWindowRect, KillTimer,
    LoadCursorW, PostMessageW, RegisterClassW, SetCursor, SetTimer, ShowWindow,
    UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST, IDC_ARROW, IDC_HAND, MA_NOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_APP,
    WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_RBUTTONDOWN,
    WM_SETCURSOR, WM_TIMER, WNDCLASSW, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E_200B;
const AC_SRC_OVER_U8: u8 = 0;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_APP_SHOW_MENU: u32 = WM_APP + 21;
const WM_APP_HIDE_MENU: u32 = WM_APP + 22;
const TIMER_DISMISS_ID: usize = 201;
const TIMER_ANIM_ID: usize = 202;

/// 阴影透明外边距（dp），确保柔和多层投影绝不被窗口边缘裁切
const SHADOW_PAD_X_DP: f32 = 16.0;
const SHADOW_PAD_TOP_DP: f32 = 12.0;
const SHADOW_PAD_BOTTOM_DP: f32 = 20.0;

#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum MenuIcon {
    None,
    Check,
    Pin,
    Unpin,
    Forget,
    Block,
    Punct,
    Snippets,
    Dict,
    Settings,
    Toolbar,
    Voice,
    Recorder,
    Subtitle,
    Panel,
    Clipboard,
    User,
    Info,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LiveDot {
    Recording,
    Accent,
}

#[derive(Clone, Copy)]
pub(crate) enum MenuAnchor {
    /// 右下角（或四边）任务栏图标右键：由 Per-Monitor v2 物理光标 + 工作区/任务栏边精准锚定
    TaskbarTray,
    /// 从桌面悬浮工具栏呼出：按工具栏可见外框自动上方/下方 + 左/右对齐
    Toolbar { rect: RECT },
    /// 候选窗等任意光标处右键菜单
    Cursor { prefer_above: bool },
}

#[derive(Clone)]
pub(crate) struct QuickTile {
    pub id: u32,
    pub glyph: String,
    pub caption: String,
    pub active: bool,
}

#[derive(Clone)]
pub(crate) enum MenuEntry {
    QuickRow(Vec<QuickTile>),
    Item {
        id: u32,
        label: String,
        shortcut: String,
        badge: Option<String>,
        icon: MenuIcon,
        danger: bool,
        checked: bool,
        toggle: Option<bool>,
        live_dot: Option<LiveDot>,
    },
    Separator,
}

pub(crate) struct MenuRequest {
    pub x: i32,
    pub y: i32,
    pub anchor: MenuAnchor,
    pub accent: u8,
    pub light: bool,
    pub entries: Vec<MenuEntry>,
    pub on_pick: Arc<dyn Fn(u32) + Send + Sync>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HitKey {
    Row(usize),
    Tile(usize, usize),
}

#[derive(Clone, Copy)]
struct HitZone {
    key: HitKey,
    cmd_id: u32,
    /// 位于卡片内部局部坐标（不含阴影边距）
    rect: RECT,
}

struct MenuRuntime {
    hwnd: isize,
    visible: bool,
    hover_key: Option<HitKey>,
    /// 行悬停柔和滑移动画状态（局部坐标 Y 与透明度）
    hover_row_y: f32,
    hover_row_alpha: f32,
    hover_row_target_y: f32,
    hover_row_has_target: bool,
    /// 弹出 110ms 轻盈淡入上浮动画
    open_started: Option<Instant>,
    open_from_below: bool,
    anim_running: bool,
    dpi: u32,
    accent: u8,
    light: bool,
    /// 可见卡片宽高（不含阴影）
    card_w: i32,
    card_h: i32,
    /// 窗口透明边距（像素）
    pad_x: i32,
    pad_top: i32,
    pad_bottom: i32,
    /// 可见卡片最终屏幕左上角坐标（不含阴影）
    card_screen_x: i32,
    card_screen_y: i32,
    entries: Vec<MenuEntry>,
    hits: Vec<HitZone>,
    sep_ys: Vec<f32>,
    on_pick: Option<Arc<dyn Fn(u32) + Send + Sync>>,
    pending_show: Option<MenuRequest>,
    prev_lbtn_down: bool,
    prev_rbtn_down: bool,
    prev_esc_down: bool,
}

impl Default for MenuRuntime {
    fn default() -> Self {
        Self {
            hwnd: 0,
            visible: false,
            hover_key: None,
            hover_row_y: 0.0,
            hover_row_alpha: 0.0,
            hover_row_target_y: 0.0,
            hover_row_has_target: false,
            open_started: None,
            open_from_below: true,
            anim_running: false,
            dpi: 96,
            accent: 0,
            light: true,
            card_w: 236,
            card_h: 200,
            pad_x: 16,
            pad_top: 12,
            pad_bottom: 20,
            card_screen_x: 0,
            card_screen_y: 0,
            entries: Vec::new(),
            hits: Vec::new(),
            sep_ys: Vec::new(),
            on_pick: None,
            pending_show: None,
            prev_lbtn_down: false,
            prev_rbtn_down: false,
            prev_esc_down: false,
        }
    }
}

static MENU_RT: OnceLock<Mutex<MenuRuntime>> = OnceLock::new();

fn rt() -> &'static Mutex<MenuRuntime> {
    MENU_RT.get_or_init(|| Mutex::new(MenuRuntime::default()))
}

#[derive(Clone, Copy)]
enum MenuTextStyle {
    Label,
    LabelBold,
    Shortcut,
    Badge,
    TileGlyph,
    TileCap,
}

#[derive(Clone, Copy)]
enum MenuTextAlign {
    Left,
    Center,
    Right,
}

struct MenuTextCmd {
    text: String,
    rect: RECT,
    color: COLORREF,
    style: MenuTextStyle,
    align: MenuTextAlign,
}

struct MenuD2dRenderer {
    _d2d_factory: ID2D1Factory,
    dc_target: ID2D1DCRenderTarget,
    dw_factory: IDWriteFactory,
    dpi: u32,
    f_label: IDWriteTextFormat,
    f_label_bold: IDWriteTextFormat,
    f_short: IDWriteTextFormat,
    f_badge: IDWriteTextFormat,
    f_tile_glyph: IDWriteTextFormat,
    f_tile_cap: IDWriteTextFormat,
}

thread_local! {
    static MENU_D2D: RefCell<Option<MenuD2dRenderer>> = const { RefCell::new(None) };
}

impl MenuD2dRenderer {
    unsafe fn make_fmt(
        dw: &IDWriteFactory,
        weight: DWRITE_FONT_WEIGHT,
        px: f32,
    ) -> Option<IDWriteTextFormat> {
        let face = to_wide("Microsoft YaHei UI");
        let locale = to_wide("zh-CN");
        let fmt = dw
            .CreateTextFormat(
                WinPcwstr(face.as_ptr()),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                px.max(8.0),
                WinPcwstr(locale.as_ptr()),
            )
            .ok()?;
        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        Some(fmt)
    }

    unsafe fn build_formats(
        dw: &IDWriteFactory,
        dpi: u32,
    ) -> Option<(
        IDWriteTextFormat,
        IDWriteTextFormat,
        IDWriteTextFormat,
        IDWriteTextFormat,
        IDWriteTextFormat,
        IDWriteTextFormat,
    )> {
        let scale = 0.94f32;
        Some((
            Self::make_fmt(dw, DWRITE_FONT_WEIGHT_NORMAL, dp(13, dpi) as f32 * scale)?,
            Self::make_fmt(dw, DWRITE_FONT_WEIGHT_SEMI_BOLD, dp(13, dpi) as f32 * scale)?,
            Self::make_fmt(dw, DWRITE_FONT_WEIGHT_NORMAL, dp(11, dpi) as f32 * scale)?,
            Self::make_fmt(dw, DWRITE_FONT_WEIGHT_MEDIUM, dp(10, dpi) as f32 * 0.96)?,
            Self::make_fmt(dw, DWRITE_FONT_WEIGHT_SEMI_BOLD, dp(14, dpi) as f32 * scale)?,
            Self::make_fmt(dw, DWRITE_FONT_WEIGHT_NORMAL, dp(11, dpi) as f32 * 0.92)?,
        ))
    }

    unsafe fn create(dpi: u32) -> Option<Self> {
        let d2d_factory: ID2D1Factory =
            D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok()?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let dc_target = d2d_factory.CreateDCRenderTarget(&props).ok()?;
        let dw_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
        let (f_label, f_label_bold, f_short, f_badge, f_tile_glyph, f_tile_cap) =
            Self::build_formats(&dw_factory, dpi)?;
        Some(Self {
            _d2d_factory: d2d_factory,
            dc_target,
            dw_factory,
            dpi,
            f_label,
            f_label_bold,
            f_short,
            f_badge,
            f_tile_glyph,
            f_tile_cap,
        })
    }

    unsafe fn ensure_dpi(&mut self, dpi: u32) {
        if self.dpi != dpi {
            if let Some((a, b, c, d, e, f)) = Self::build_formats(&self.dw_factory, dpi) {
                self.f_label = a;
                self.f_label_bold = b;
                self.f_short = c;
                self.f_badge = d;
                self.f_tile_glyph = e;
                self.f_tile_cap = f;
                self.dpi = dpi;
            }
        }
    }

    unsafe fn draw_all(
        &mut self,
        mem_dc: HDC,
        w: i32,
        h: i32,
        dpi: u32,
        cmds: &[MenuTextCmd],
    ) -> bool {
        if cmds.is_empty() {
            return true;
        }
        self.ensure_dpi(dpi);
        let sub_rc = WinRect {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        if self
            .dc_target
            .BindDC(WinHdc(mem_dc as *mut _), &sub_rc)
            .is_err()
        {
            return false;
        }
        self.dc_target.BeginDraw();
        self.dc_target
            .SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        for cmd in cmds {
            let fmt = match cmd.style {
                MenuTextStyle::Label => &self.f_label,
                MenuTextStyle::LabelBold => &self.f_label_bold,
                MenuTextStyle::Shortcut => &self.f_short,
                MenuTextStyle::Badge => &self.f_badge,
                MenuTextStyle::TileGlyph => &self.f_tile_glyph,
                MenuTextStyle::TileCap => &self.f_tile_cap,
            };
            let align = match cmd.align {
                MenuTextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                MenuTextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                MenuTextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            let _ = fmt.SetTextAlignment(align);
            let r = (cmd.color & 0xFF) as f32 / 255.0;
            let g = ((cmd.color >> 8) & 0xFF) as f32 / 255.0;
            let b = ((cmd.color >> 16) & 0xFF) as f32 / 255.0;
            if let Ok(brush) = self
                .dc_target
                .CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a: 1.0 }, None)
            {
                let wide: Vec<u16> = cmd.text.encode_utf16().collect();
                let lrc = D2D_RECT_F {
                    left: cmd.rect.left as f32,
                    top: cmd.rect.top as f32,
                    right: cmd.rect.right as f32,
                    bottom: cmd.rect.bottom as f32,
                };
                self.dc_target.DrawText(
                    &wide,
                    fmt,
                    &lrc,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
        }
        self.dc_target.EndDraw(None, None).is_ok()
    }
}

#[inline]
fn colorref_to_argb(c: COLORREF) -> u32 {
    let r = (c & 0xFF) as u8;
    let g = ((c >> 8) & 0xFF) as u8;
    let b = ((c >> 16) & 0xFF) as u8;
    argb(255, r, g, b)
}

#[inline]
fn argb_to_colorref(c: u32) -> COLORREF {
    let r = ((c >> 16) & 0xFF) as u8;
    let g = ((c >> 8) & 0xFF) as u8;
    let b = (c & 0xFF) as u8;
    rgb(r, g, b)
}

#[inline]
fn with_alpha(c: u32, alpha: u8) -> u32 {
    (c & 0x00FF_FFFF) | ((alpha as u32) << 24)
}

#[inline]
fn blend_argb(base: u32, over: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    let r = (((base >> 16) & 0xFF) as f32 * inv + ((over >> 16) & 0xFF) as f32 * t).round() as u8;
    let g = (((base >> 8) & 0xFF) as f32 * inv + ((over >> 8) & 0xFF) as f32 * t).round() as u8;
    let b = ((base & 0xFF) as f32 * inv + (over & 0xFF) as f32 * t).round() as u8;
    argb(255, r, g, b)
}

unsafe fn with_pargb_graphics(
    bits: *mut u8,
    w: i32,
    h: i32,
    f: impl FnOnce(*mut GpGraphics),
) {
    if bits.is_null() || w <= 0 || h <= 0 {
        return;
    }
    let mut bmp: *mut GpBitmap = null_mut();
    if GdipCreateBitmapFromScan0(w, h, w * 4, PIXEL_FORMAT_32BPP_PARGB, bits, &mut bmp) != 0
        || bmp.is_null()
    {
        return;
    }
    let mut g: *mut GpGraphics = null_mut();
    if GdipGetImageGraphicsContext(bmp as *mut GpImage, &mut g) == 0 && !g.is_null() {
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        f(g);
        GdipDeleteGraphics(g);
    }
    GdipDisposeImage(bmp as *mut GpImage);
}

/// 必须在主 UI 线程初始化一次，创建隐藏的白瓷浮岛自绘弹出菜单窗口
pub(crate) unsafe fn init_popup_menu_window() {
    let hinst = GetModuleHandleW(null());
    let cls = to_wide("TongjiaModernPopupMenuV2");
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(menu_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: null_mut(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: cls.as_ptr(),
    };
    RegisterClassW(&wc);

    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        cls.as_ptr(),
        to_wide("TongjiaMenu").as_ptr(),
        WS_POPUP | WS_CLIPSIBLINGS,
        0,
        0,
        240,
        200,
        null_mut(),
        null_mut(),
        hinst,
        null_mut(),
    );
    if !hwnd.is_null() {
        rt().lock().unwrap().hwnd = hwnd as isize;
    }
}

/// 线程安全弹出自定义白瓷浮岛菜单
pub(crate) fn show_popup_menu(req: MenuRequest) {
    let hwnd = {
        let mut guard = rt().lock().unwrap();
        let h = guard.hwnd;
        guard.pending_show = Some(req);
        h
    };
    if hwnd != 0 {
        unsafe {
            PostMessageW(hwnd as HWND, WM_APP_SHOW_MENU, 0, 0);
        }
    }
}

/// 线程安全关闭自定义菜单
pub(crate) fn hide_popup_menu() {
    let hwnd = {
        let guard = rt().lock().unwrap();
        if !guard.visible {
            return;
        }
        guard.hwnd
    };
    if hwnd != 0 {
        unsafe {
            PostMessageW(hwnd as HWND, WM_APP_HIDE_MENU, 0, 0);
        }
    }
}

unsafe fn make_font(px: i32, weight: i32) -> HFONT {
    let face = to_wide("Microsoft YaHei UI");
    CreateFontW(
        -px,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        1,
        0,
        0,
        ANTIALIASED_QUALITY as u32,
        0,
        face.as_ptr(),
    )
}

unsafe fn measure_w(hdc: HDC, font: HFONT, text: &str) -> i32 {
    if text.is_empty() {
        return 0;
    }
    let old = SelectObject(hdc, font as _);
    let w: Vec<u16> = text.encode_utf16().collect();
    let mut sz = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(hdc, w.as_ptr(), w.len() as i32, &mut sz);
    SelectObject(hdc, old);
    sz.cx
}

unsafe fn make_round_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> *mut GpPath {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.5);
    let d = r * 2.0;
    let mut path: *mut GpPath = null_mut();
    GdipCreatePath(FillModeAlternate, &mut path);
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);
    path
}

unsafe fn fill_round_rect(
    g: *mut GpGraphics,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    color: u32,
) {
    let path = make_round_rect_path(x, y, w, h, r);
    let mut brush: *mut GpSolidFill = null_mut();
    GdipCreateSolidFill(color, &mut brush);
    GdipFillPath(g, brush as *mut GpBrush, path);
    GdipDeleteBrush(brush as *mut GpBrush);
    GdipDeletePath(path);
}

unsafe fn stroke_round_rect(
    g: *mut GpGraphics,
    pen: *mut GpPen,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
) {
    let path = make_round_rect_path(x, y, w, h, r);
    GdipDrawPath(g, pen, path);
    GdipDeletePath(path);
}

unsafe fn fill_dot(g: *mut GpGraphics, cx: f32, cy: f32, r: f32, color: u32) {
    let mut brush: *mut GpSolidFill = null_mut();
    GdipCreateSolidFill(color, &mut brush);
    GdipFillEllipse(g, brush as *mut GpBrush, cx - r, cy - r, r * 2.0, r * 2.0);
    GdipDeleteBrush(brush as *mut GpBrush);
}

/// 顶栏「中文标点 / 英文标点」几何居中矢量图标
unsafe fn draw_quick_punct_glyph(g: *mut GpGraphics, r: RECT, dpi: u32, chinese: bool, color: u32) {
    let cx = (r.left + r.right) as f32 * 0.5;
    let cy = (r.top + r.bottom) as f32 * 0.5;
    let s = dp(13, dpi) as f32;
    let stroke = (s * 0.14).clamp(1.4, 2.0);
    let mut pen: *mut GpPen = null_mut();
    GdipCreatePen1(color, stroke, UnitPixel, &mut pen);
    GdipSetPenStartCap(pen, LineCapRound);
    GdipSetPenEndCap(pen, LineCapRound);
    GdipSetPenLineJoin(pen, LineJoinRound);
    if chinese {
        let r_o = s * 0.21;
        let ox = cx - s * 0.30;
        let oy = cy + s * 0.02;
        GdipDrawEllipse(g, pen, ox - r_o, oy - r_o, r_o * 2.0, r_o * 2.0);
        let kx = cx + s * 0.28;
        let ky = cy - s * 0.04;
        fill_dot(g, kx, ky, (s * 0.115).max(1.3), color);
        GdipDrawLine(
            g,
            pen,
            kx + s * 0.02,
            ky + s * 0.04,
            kx - s * 0.12,
            ky + s * 0.27,
        );
    } else {
        let dx = cx - s * 0.22;
        let dy = cy + s * 0.10;
        fill_dot(g, dx, dy, (s * 0.115).max(1.3), color);
        let kx = cx + s * 0.22;
        let ky = cy + s * 0.04;
        fill_dot(g, kx, ky, (s * 0.11).max(1.2), color);
        GdipDrawLine(
            g,
            pen,
            kx + s * 0.01,
            ky + s * 0.04,
            kx - s * 0.10,
            ky + s * 0.24,
        );
    }
    GdipDeletePen(pen);
}

/// 精致 Win11 圆端抗锯齿 14.5dp 矢量图标（含专属录音笔、实时字幕与修正后的输入板图标）
unsafe fn draw_menu_icon(g: *mut GpGraphics, icon: MenuIcon, cx: f32, cy: f32, s: f32, color: u32) {
    if icon == MenuIcon::None {
        return;
    }
    let mut pen: *mut GpPen = null_mut();
    let stroke = (s * 0.118).clamp(1.4, 2.0);
    GdipCreatePen1(color, stroke, UnitPixel, &mut pen);
    GdipSetPenStartCap(pen, LineCapRound);
    GdipSetPenEndCap(pen, LineCapRound);
    GdipSetPenLineJoin(pen, LineJoinRound);

    match icon {
        MenuIcon::Check => {
            GdipDrawLine(g, pen, cx - s * 0.30, cy + s * 0.02, cx - s * 0.07, cy + s * 0.26);
            GdipDrawLine(g, pen, cx - s * 0.07, cy + s * 0.26, cx + s * 0.34, cy - s * 0.24);
        }
        MenuIcon::Pin => {
            GdipDrawLine(g, pen, cx - s * 0.30, cy - s * 0.32, cx + s * 0.30, cy - s * 0.32);
            GdipDrawLine(g, pen, cx, cy - s * 0.12, cx, cy + s * 0.34);
            GdipDrawLine(g, pen, cx - s * 0.22, cy + s * 0.10, cx, cy - s * 0.14);
            GdipDrawLine(g, pen, cx + s * 0.22, cy + s * 0.10, cx, cy - s * 0.14);
        }
        MenuIcon::Unpin => {
            GdipDrawLine(g, pen, cx - s * 0.28, cy - s * 0.30, cx + s * 0.28, cy - s * 0.30);
            GdipDrawLine(g, pen, cx, cy - s * 0.10, cx, cy + s * 0.32);
            GdipDrawLine(g, pen, cx - s * 0.34, cy - s * 0.34, cx + s * 0.34, cy + s * 0.34);
        }
        MenuIcon::Forget => {
            GdipDrawLine(g, pen, cx - s * 0.28, cy - s * 0.06, cx + s * 0.26, cy - s * 0.06);
            GdipDrawLine(g, pen, cx - s * 0.28, cy - s * 0.06, cx - s * 0.08, cy - s * 0.26);
            GdipDrawLine(g, pen, cx - s * 0.28, cy - s * 0.06, cx - s * 0.08, cy + s * 0.14);
            GdipDrawLine(g, pen, cx + s * 0.26, cy - s * 0.06, cx + s * 0.26, cy + s * 0.26);
            GdipDrawLine(g, pen, cx - s * 0.02, cy + s * 0.26, cx + s * 0.26, cy + s * 0.26);
        }
        MenuIcon::Block => {
            let r = s * 0.34;
            GdipDrawEllipse(g, pen, cx - r, cy - r, r * 2.0, r * 2.0);
            let d = r * 0.66;
            GdipDrawLine(g, pen, cx - d, cy - d, cx + d, cy + d);
        }
        MenuIcon::Punct => {
            let r_dot = s * 0.17;
            GdipDrawEllipse(g, pen, cx - s * 0.34, cy - s * 0.12, r_dot * 2.0, r_dot * 2.0);
            fill_dot(g, cx + s * 0.24, cy - s * 0.02, s * 0.095, color);
            GdipDrawLine(g, pen, cx + s * 0.26, cy + s * 0.05, cx + s * 0.14, cy + s * 0.28);
        }
        MenuIcon::Toolbar => {
            // 精致圆角矩形悬浮条图标 + 内部三个微型控件点
            let w = s * 0.84;
            let h = s * 0.44;
            stroke_round_rect(g, pen, cx - w * 0.5, cy - h * 0.5, w, h, s * 0.16);
            let dr = (s * 0.068).max(1.0);
            fill_dot(g, cx - s * 0.20, cy, dr, color);
            fill_dot(g, cx, cy, dr, color);
            fill_dot(g, cx + s * 0.20, cy, dr, color);
        }
        MenuIcon::Voice => {
            let mw = s * 0.30;
            let mh = s * 0.48;
            stroke_round_rect(g, pen, cx - mw * 0.5, cy - s * 0.38, mw, mh, mw * 0.5);
            let ar = s * 0.29;
            GdipDrawArc(g, pen, cx - ar, cy - s * 0.24, ar * 2.0, ar * 1.85, 10.0, 160.0);
            GdipDrawLine(g, pen, cx, cy + s * 0.26, cx, cy + s * 0.39);
            GdipDrawLine(g, pen, cx - s * 0.16, cy + s * 0.39, cx + s * 0.16, cy + s * 0.39);
        }
        MenuIcon::Recorder => {
            // 专属 AI 录音笔：同心圆外环 + 居中实心录音点
            let ro = s * 0.36;
            GdipDrawEllipse(g, pen, cx - ro, cy - ro, ro * 2.0, ro * 2.0);
            fill_dot(g, cx, cy, (s * 0.15).max(1.8), color);
        }
        MenuIcon::Subtitle => {
            // 专属实时双语字幕：宽屏圆角字幕框 + 两行交错双语字幕条
            let w = s * 0.82;
            let h = s * 0.62;
            stroke_round_rect(g, pen, cx - w * 0.5, cy - h * 0.5, w, h, s * 0.15);
            GdipDrawLine(g, pen, cx - s * 0.23, cy - s * 0.04, cx + s * 0.03, cy - s * 0.04);
            GdipDrawLine(g, pen, cx + s * 0.13, cy - s * 0.04, cx + s * 0.24, cy - s * 0.04);
            GdipDrawLine(g, pen, cx - s * 0.23, cy + s * 0.14, cx - s * 0.10, cy + s * 0.14);
            GdipDrawLine(g, pen, cx + s * 0.01, cy + s * 0.14, cx + s * 0.24, cy + s * 0.14);
        }
        MenuIcon::Panel => {
            // 统一「输入板」图标：圆角输入面板 + 上方短语横条 + 下方短条与右侧符号微点（与设置页一致）
            let w = s * 0.78;
            let h = s * 0.72;
            stroke_round_rect(g, pen, cx - w * 0.5, cy - h * 0.5, w, h, s * 0.16);
            GdipDrawLine(g, pen, cx - s * 0.20, cy - s * 0.12, cx + s * 0.20, cy - s * 0.12);
            GdipDrawLine(g, pen, cx - s * 0.20, cy + s * 0.12, cx + s * 0.02, cy + s * 0.12);
            fill_dot(g, cx + s * 0.17, cy + s * 0.12, (s * 0.075).max(1.1), color);
        }
        MenuIcon::Clipboard => {
            let w = s * 0.64;
            let h = s * 0.72;
            stroke_round_rect(g, pen, cx - w * 0.5, cy - h * 0.42, w, h, s * 0.14);
            let cw = s * 0.30;
            let ch = s * 0.16;
            stroke_round_rect(g, pen, cx - cw * 0.5, cy - h * 0.52, cw, ch, s * 0.07);
            GdipDrawLine(g, pen, cx - s * 0.14, cy + s * 0.01, cx + s * 0.14, cy + s * 0.01);
            GdipDrawLine(g, pen, cx - s * 0.14, cy + s * 0.19, cx + s * 0.08, cy + s * 0.19);
        }
        MenuIcon::User => {
            let hr = s * 0.18;
            GdipDrawEllipse(g, pen, cx - hr, cy - s * 0.34, hr * 2.0, hr * 2.0);
            let sr = s * 0.34;
            GdipDrawArc(g, pen, cx - sr, cy + s * 0.08, sr * 2.0, sr * 1.55, 195.0, 150.0);
        }
        MenuIcon::Info => {
            let r = s * 0.36;
            GdipDrawEllipse(g, pen, cx - r, cy - r, r * 2.0, r * 2.0);
            fill_dot(g, cx, cy - s * 0.15, (s * 0.06).max(0.95), color);
            GdipDrawLine(g, pen, cx, cy - s * 0.01, cx, cy + s * 0.20);
        }
        MenuIcon::Snippets => {
            let w = s * 0.72;
            let h = s * 0.68;
            stroke_round_rect(g, pen, cx - w * 0.5, cy - h * 0.5, w, h, s * 0.16);
            GdipDrawLine(g, pen, cx - w * 0.5 + s * 0.06, cy - h * 0.12, cx + w * 0.5 - s * 0.06, cy - h * 0.12);
            GdipDrawLine(g, pen, cx - w * 0.24, cy + h * 0.14, cx + w * 0.24, cy + h * 0.14);
        }
        MenuIcon::Dict => {
            let w = s * 0.64;
            let h = s * 0.72;
            stroke_round_rect(g, pen, cx - w * 0.5, cy - h * 0.5, w, h, s * 0.14);
            let spine_x = cx - w * 0.18;
            GdipDrawLine(g, pen, spine_x, cy - h * 0.46, spine_x, cy + h * 0.46);
            GdipDrawLine(g, pen, spine_x + s * 0.12, cy - s * 0.10, cx + w * 0.28, cy - s * 0.10);
            GdipDrawLine(g, pen, spine_x + s * 0.12, cy + s * 0.12, cx + w * 0.24, cy + s * 0.12);
        }
        MenuIcon::Settings => {
            let y1 = cy - s * 0.18;
            let y2 = cy + s * 0.18;
            let k1 = cx - s * 0.12;
            let k2 = cx + s * 0.14;
            let kr = s * 0.135;
            GdipDrawLine(g, pen, cx - s * 0.36, y1, k1 - kr, y1);
            GdipDrawLine(g, pen, k1 + kr, y1, cx + s * 0.36, y1);
            GdipDrawEllipse(g, pen, k1 - kr, y1 - kr, kr * 2.0, kr * 2.0);
            GdipDrawLine(g, pen, cx - s * 0.36, y2, k2 - kr, y2);
            GdipDrawLine(g, pen, k2 + kr, y2, cx + s * 0.36, y2);
            GdipDrawEllipse(g, pen, k2 - kr, y2 - kr, kr * 2.0, kr * 2.0);
        }
        MenuIcon::None => {}
    }
    GdipDeletePen(pen);
}

unsafe fn draw_mini_toggle(
    g: *mut GpGraphics,
    right_x: f32,
    cy: f32,
    dpi: u32,
    on: bool,
    light: bool,
    theme: &Theme,
) {
    let tw = dp(29, dpi) as f32;
    let th = dp(16, dpi) as f32;
    let x = right_x - tw;
    let y = cy - th * 0.5;
    let r = th * 0.5;

    if on {
        fill_round_rect(g, x, y, tw, th, r, theme.brand);
        let kr = (th - dp(4, dpi) as f32) * 0.5;
        let kx = x + tw - r;
        fill_dot(g, kx, cy, kr, argb(255, 255, 255, 255));
    } else {
        let track_bg = if light {
            argb(255, 206, 209, 222)
        } else {
            argb(255, 76, 79, 98)
        };
        fill_round_rect(g, x, y, tw, th, r, track_bg);
        let kr = (th - dp(4, dpi) as f32) * 0.5;
        let kx = x + r;
        fill_dot(g, kx, cy, kr, argb(255, 255, 255, 255));
    }
}

/// 纯函数定位引擎：根据锚点类型、物理工作区与显示器矩形计算卡片左上角 `(card_x, card_y)` 与弹出方向 `from_below`
pub(crate) fn compute_menu_position(
    anchor: MenuAnchor,
    anchor_pt: POINT,
    win_w: i32,
    win_h: i32,
    work: RECT,
    monitor: RECT,
    dpi: u32,
) -> (i32, i32, bool) {
    let edge_margin = dp(12, dpi);
    let min_x = work.left + edge_margin;
    let max_x = (work.right - win_w - edge_margin).max(min_x);
    let min_y = work.top + edge_margin;
    let max_y = (work.bottom - win_h - edge_margin).max(min_y);

    match anchor {
        MenuAnchor::TaskbarTray => {
            let gap = dp(10, dpi);
            let tight_min_x = work.left + gap;
            let tight_max_x = (work.right - win_w - gap).max(tight_min_x);
            let tight_min_y = work.top + gap;
            let tight_max_y = (work.bottom - win_h - gap).max(tight_min_y);
            // 自动判别任务栏处于显示器哪一侧（Win11 默认在底部，亦兼容上/左/右任务栏）
            let bottom_bar = (monitor.bottom - work.bottom).max(0);
            let top_bar = (work.top - monitor.top).max(0);
            let right_bar = (monitor.right - work.right).max(0);
            let left_bar = (work.left - monitor.left).max(0);

            if top_bar > bottom_bar && top_bar >= left_bar && top_bar >= right_bar {
                let x = (anchor_pt.x - win_w / 2).clamp(min_x, max_x);
                let y = (work.top + gap).clamp(tight_min_y, tight_max_y);
                (x, y, false)
            } else if left_bar > bottom_bar && left_bar >= right_bar {
                let x = (work.left + gap).clamp(tight_min_x, tight_max_x);
                let y = (anchor_pt.y - win_h / 2).clamp(min_y, max_y);
                (x, y, true)
            } else if right_bar > bottom_bar {
                let x = (work.right - win_w - gap).clamp(tight_min_x, tight_max_x);
                let y = (anchor_pt.y - win_h / 2).clamp(min_y, max_y);
                (x, y, true)
            } else {
                // 底部任务栏（或自动隐藏任务栏）：紧贴工作区底缘上方 10dp，水平以图标为中心对齐
                let x = (anchor_pt.x - win_w / 2).clamp(min_x, max_x);
                let y = (work.bottom - win_h - gap).clamp(tight_min_y, tight_max_y);
                (x, y, true)
            }
        }
        MenuAnchor::Toolbar { rect } => {
            let gap = dp(8, dpi);
            let work_mid_x = (work.left + work.right) / 2;
            let bar_mid_x = (rect.left + rect.right) / 2;
            let raw_x = if bar_mid_x >= work_mid_x {
                rect.right - win_w
            } else {
                rect.left
            };
            let x = raw_x.clamp(min_x, max_x);
            let above_y = rect.top - win_h - gap;
            if above_y >= min_y {
                (x, above_y.clamp(min_y, max_y), true)
            } else {
                let below_y = rect.bottom + gap;
                (x, below_y.clamp(min_y, max_y), false)
            }
        }
        MenuAnchor::Cursor { prefer_above } => {
            let gap = dp(6, dpi);
            let margin = dp(8, dpi);
            let cx_min = work.left + margin;
            let cx_max = (work.right - win_w - margin).max(cx_min);
            let cy_min = work.top + margin;
            let cy_max = (work.bottom - win_h - margin).max(cy_min);
            let x = anchor_pt.x.clamp(cx_min, cx_max);
            if prefer_above {
                let above = anchor_pt.y - win_h - gap;
                if above >= cy_min {
                    (x, above.clamp(cy_min, cy_max), true)
                } else {
                    ((x), (anchor_pt.y + gap).clamp(cy_min, cy_max), false)
                }
            } else {
                let below = anchor_pt.y + dp(4, dpi);
                if below + win_h <= work.bottom - margin {
                    (x, below.clamp(cy_min, cy_max), false)
                } else {
                    (x, (anchor_pt.y - win_h - dp(4, dpi)).clamp(cy_min, cy_max), true)
                }
            }
        }
    }
}

/// 在 Per-Monitor v2 进程里校准任务栏右键的权威物理坐标，彻底根治 DPI 虚拟化宿主传错坐标或 `(0, 0)` 的 Bug
unsafe fn resolve_taskbar_physical_point(fallback_x: i32, fallback_y: i32) -> POINT {
    let mut cur = POINT { x: 0, y: 0 };
    if GetCursorPos(&mut cur) != 0 {
        let mon = MonitorFromPoint(cur, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if !mon.is_null() && GetMonitorInfoW(mon, &mut mi) != 0 {
            let m = mi.rcMonitor;
            let w = mi.rcWork;
            let pad = 64;
            let near_taskbar = cur.y >= w.bottom - pad
                || cur.y <= w.top + pad
                || cur.x <= w.left + pad
                || cur.x >= w.right - pad
                || (cur.x >= m.left && cur.x <= m.right && cur.y >= m.top && cur.y <= m.bottom);
            if near_taskbar {
                return cur;
            }
        }
        return cur;
    }

    // 极端键盘触发兜底：直接查询主任务栏窗口右下区域
    let tray_cls = to_wide("Shell_TrayWnd");
    let tray_hwnd = FindWindowW(tray_cls.as_ptr(), null());
    if !tray_hwnd.is_null() {
        let mut tr: RECT = std::mem::zeroed();
        if GetWindowRect(tray_hwnd, &mut tr) != 0 && tr.right > tr.left {
            return POINT {
                x: tr.right - 96,
                y: tr.top,
            };
        }
    }
    POINT {
        x: fallback_x,
        y: fallback_y,
    }
}

unsafe fn layout_and_show(hwnd: HWND) {
    let Some(req) = rt().lock().unwrap().pending_show.take() else {
        return;
    };
    if req.entries.is_empty() {
        return;
    }

    let anchor_pt = match req.anchor {
        MenuAnchor::TaskbarTray => resolve_taskbar_physical_point(req.x, req.y),
        MenuAnchor::Toolbar { rect } => POINT {
            x: (rect.left + rect.right) / 2,
            y: (rect.top + rect.bottom) / 2,
        },
        MenuAnchor::Cursor { .. } => {
            if req.x == 0 && req.y == 0 {
                let mut cur = POINT { x: 0, y: 0 };
                let _ = GetCursorPos(&mut cur);
                cur
            } else {
                POINT { x: req.x, y: req.y }
            }
        }
    };

    let mon = MonitorFromPoint(anchor_pt, MONITOR_DEFAULTTONEAREST);
    let mut dpi_x: u32 = 96;
    let mut dpi_y: u32 = 96;
    let dpi = if !mon.is_null()
        && GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) == 0
        && dpi_x >= 96
    {
        dpi_x
    } else {
        GetDpiForWindow(hwnd).max(96)
    };

    let pad_x = dp(8, dpi);
    let pad_y = dp(8, dpi);
    let row_h = dp(33, dpi);
    let quick_h = dp(50, dpi);
    let quick_gap = dp(6, dpi);
    let sep_h = dp(11, dpi);
    let icon_col = dp(24, dpi);
    let inner_pad = dp(10, dpi);
    let gap_shortcut = dp(18, dpi);
    let toggle_w = dp(32, dpi);
    let dot_w = dp(14, dpi);

    let hdc = CreateCompatibleDC(null_mut());
    let f_label = make_font(dp(13, dpi), FW_SEMIBOLD as i32);
    let f_short = make_font(dp(11, dpi), FW_NORMAL as i32);
    let mut max_label_w = 0i32;
    let mut max_right_w = 0i32;
    let mut has_quick_row = false;
    for e in &req.entries {
        match e {
            MenuEntry::QuickRow(tiles) if !tiles.is_empty() => {
                has_quick_row = true;
            }
            MenuEntry::Item {
                label,
                shortcut,
                badge,
                toggle,
                live_dot,
                ..
            } => {
                max_label_w = max_label_w.max(measure_w(hdc, f_label, label));
                if toggle.is_some() {
                    max_right_w = max_right_w.max(toggle_w);
                } else if live_dot.is_some() {
                    max_right_w = max_right_w.max(dot_w);
                } else if let Some(b) = badge {
                    max_right_w = max_right_w.max(measure_w(hdc, f_short, b) + dp(14, dpi));
                } else {
                    max_right_w = max_right_w.max(measure_w(hdc, f_short, shortcut));
                }
            }
            _ => {}
        }
    }
    DeleteObject(f_label as _);
    DeleteObject(f_short as _);
    DeleteDC(hdc);

    let extra_right = if max_right_w > 0 {
        gap_shortcut + max_right_w
    } else {
        0
    };
    let min_w = if has_quick_row {
        dp(238, dpi)
    } else {
        dp(176, dpi)
    };
    let card_w = (pad_x * 2 + inner_pad * 2 + icon_col + max_label_w + extra_right)
        .max(min_w)
        .min(dp(278, dpi));

    let mut cur_y = pad_y;
    let mut hits: Vec<HitZone> = Vec::new();
    let mut sep_ys: Vec<f32> = Vec::new();
    for (idx, e) in req.entries.iter().enumerate() {
        match e {
            MenuEntry::QuickRow(tiles) if !tiles.is_empty() => {
                let n = tiles.len() as i32;
                let avail_w = card_w - pad_x * 2 - quick_gap * (n - 1);
                let base_w = avail_w / n;
                let mut tx = pad_x;
                for (t_idx, tile) in tiles.iter().enumerate() {
                    let tw = if t_idx as i32 == n - 1 {
                        (card_w - pad_x) - tx
                    } else {
                        base_w
                    };
                    hits.push(HitZone {
                        key: HitKey::Tile(idx, t_idx),
                        cmd_id: tile.id,
                        rect: RECT {
                            left: tx,
                            top: cur_y,
                            right: tx + tw,
                            bottom: cur_y + quick_h,
                        },
                    });
                    tx += tw + quick_gap;
                }
                cur_y += quick_h + dp(2, dpi);
            }
            MenuEntry::Item { id, .. } => {
                hits.push(HitZone {
                    key: HitKey::Row(idx),
                    cmd_id: *id,
                    rect: RECT {
                        left: pad_x,
                        top: cur_y,
                        right: card_w - pad_x,
                        bottom: cur_y + row_h,
                    },
                });
                cur_y += row_h;
            }
            MenuEntry::Separator => {
                sep_ys.push(cur_y as f32 + (sep_h as f32) * 0.5);
                cur_y += sep_h;
            }
            MenuEntry::QuickRow(_) => {}
        }
    }
    let card_h = cur_y + pad_y;

    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    let (work, monitor) = if !mon.is_null() && GetMonitorInfoW(mon, &mut mi) != 0 {
        (mi.rcWork, mi.rcMonitor)
    } else {
        let fallback = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        (
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1032,
            },
            fallback,
        )
    };

    let (card_x, card_y, from_below) =
        compute_menu_position(req.anchor, anchor_pt, card_w, card_h, work, monitor, dpi);

    let sh_pad_x = dpf(SHADOW_PAD_X_DP, dpi).ceil() as i32;
    let sh_pad_top = dpf(SHADOW_PAD_TOP_DP, dpi).ceil() as i32;
    let sh_pad_bottom = dpf(SHADOW_PAD_BOTTOM_DP, dpi).ceil() as i32;

    {
        let mut g = rt().lock().unwrap();
        g.visible = true;
        g.hover_key = None;
        g.hover_row_alpha = 0.0;
        g.hover_row_has_target = false;
        g.open_started = Some(Instant::now());
        g.open_from_below = from_below;
        g.anim_running = true;
        g.dpi = dpi;
        g.accent = req.accent;
        g.light = req.light;
        g.card_w = card_w;
        g.card_h = card_h;
        g.pad_x = sh_pad_x;
        g.pad_top = sh_pad_top;
        g.pad_bottom = sh_pad_bottom;
        g.card_screen_x = card_x;
        g.card_screen_y = card_y;
        g.entries = req.entries;
        g.hits = hits;
        g.sep_ys = sep_ys;
        g.on_pick = Some(req.on_pick);
        g.prev_lbtn_down = (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0;
        g.prev_rbtn_down = (GetAsyncKeyState(VK_RBUTTON as i32) as u16 & 0x8000) != 0;
        g.prev_esc_down = (GetAsyncKeyState(VK_ESCAPE as i32) as u16 & 0x8000) != 0;
    }

    render_layered_menu(hwnd);
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    let _ = windows_sys::Win32::UI::WindowsAndMessaging::SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
    );
    SetTimer(hwnd, TIMER_DISMISS_ID, 28, None);
    SetTimer(hwnd, TIMER_ANIM_ID, 16, None);
}

unsafe fn hide_internal(hwnd: HWND) {
    KillTimer(hwnd, TIMER_DISMISS_ID);
    KillTimer(hwnd, TIMER_ANIM_ID);
    {
        let mut g = rt().lock().unwrap();
        g.visible = false;
        g.hover_key = None;
        g.hover_row_alpha = 0.0;
        g.hover_row_has_target = false;
        g.open_started = None;
        g.anim_running = false;
        g.on_pick = None;
    }
    ShowWindow(hwnd, SW_HIDE);
}

unsafe fn ensure_anim_timer(hwnd: HWND) {
    let should_start = {
        let mut g = rt().lock().unwrap();
        if !g.anim_running && g.visible {
            g.anim_running = true;
            true
        } else {
            false
        }
    };
    if should_start {
        SetTimer(hwnd, TIMER_ANIM_ID, 16, None);
    }
}

unsafe fn tick_animation(hwnd: HWND) {
    let keep_going = {
        let mut g = rt().lock().unwrap();
        if !g.visible {
            g.anim_running = false;
            false
        } else {
            let mut active = false;
            if let Some(t0) = g.open_started {
                if t0.elapsed().as_secs_f32() < 0.125 {
                    active = true;
                } else {
                    g.open_started = None;
                }
            }
            let target_alpha = if g.hover_row_has_target { 1.0 } else { 0.0 };
            let da = target_alpha - g.hover_row_alpha;
            if da.abs() > 0.015 {
                g.hover_row_alpha += da * 0.34;
                active = true;
            } else {
                g.hover_row_alpha = target_alpha;
            }
            if g.hover_row_has_target {
                let dy = g.hover_row_target_y - g.hover_row_y;
                if dy.abs() > 0.35 {
                    g.hover_row_y += dy * 0.38;
                    active = true;
                } else {
                    g.hover_row_y = g.hover_row_target_y;
                }
            }
            g.anim_running = active;
            active
        }
    };

    render_layered_menu(hwnd);
    if !keep_going {
        KillTimer(hwnd, TIMER_ANIM_ID);
    }
}

unsafe fn render_layered_menu(hwnd: HWND) {
    let (
        dpi,
        accent,
        light,
        card_w,
        card_h,
        pad_x,
        pad_top,
        pad_bottom,
        card_screen_x,
        card_screen_y,
        hover_key,
        hover_row_y,
        hover_row_alpha,
        open_progress,
        open_from_below,
        entries,
        hits,
        sep_ys,
    ) = {
        let g = rt().lock().unwrap();
        if !g.visible {
            return;
        }
        let open_p = match g.open_started {
            Some(t0) => {
                let t = (t0.elapsed().as_secs_f32() / 0.115).clamp(0.0, 1.0);
                // cubic ease-out
                1.0 - (1.0 - t).powi(3)
            }
            None => 1.0,
        };
        (
            g.dpi.max(96),
            g.accent,
            g.light,
            g.card_w,
            g.card_h,
            g.pad_x,
            g.pad_top,
            g.pad_bottom,
            g.card_screen_x,
            g.card_screen_y,
            g.hover_key,
            g.hover_row_y,
            g.hover_row_alpha,
            open_p,
            g.open_from_below,
            g.entries.clone(),
            g.hits.clone(),
            g.sep_ys.clone(),
        )
    };

    let win_w = (card_w + pad_x * 2).max(1);
    let win_h = (card_h + pad_top + pad_bottom).max(1);
    let theme = Theme::for_accent(accent, light);

    let screen_dc = GetDC(null_mut());
    let mem_dc = CreateCompatibleDC(screen_dc);
    let mut dib_bits: *mut std::ffi::c_void = null_mut();
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = win_w;
    bmi.bmiHeader.biHeight = -win_h;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut dib_bits, null_mut(), 0);
    if dib.is_null() || dib_bits.is_null() {
        DeleteDC(mem_dc);
        ReleaseDC(null_mut(), screen_dc);
        return;
    }
    std::ptr::write_bytes(dib_bits as *mut u8, 0, (win_w * win_h * 4) as usize);
    let old_bmp = SelectObject(mem_dc, dib as _);

    let ox = pad_x as f32;
    let oy = pad_top as f32;
    let cw = card_w as f32;
    let ch = card_h as f32;
    let r_card = dpf(14.0, dpi);
    let r_item = dpf(9.0, dpi);
    let r_tile = dpf(10.0, dpi);
    let inner_pad = dp(10, dpi);
    let icon_col = dp(24, dpi);
    let icon_sz = dpf(14.5, dpi);

    // 更清晰锐利的图标墨色（响应反馈：浅色更深黑、深色更清晰）
    let icon_ink = if light {
        argb(255, 45, 48, 64)
    } else {
        argb(255, 224, 226, 238)
    };
    let danger_text = if light { rgb(198, 46, 66) } else { rgb(255, 134, 148) };
    let danger_argb = if light { argb(255, 198, 46, 66) } else { argb(255, 255, 134, 148) };
    let danger_hover_bg = if light { argb(255, 253, 236, 238) } else { argb(255, 76, 42, 50) };

    let tile_idle_bg = if light {
        argb(255, 243, 244, 249)
    } else {
        argb(255, 43, 44, 58)
    };
    let tile_active_bg = if light {
        blend_argb(theme.surface, theme.brand, 0.14)
    } else {
        blend_argb(theme.surface, theme.brand, 0.24)
    };
    let tile_hover_bg = if light {
        blend_argb(theme.surface, theme.brand, 0.21)
    } else {
        blend_argb(theme.surface, theme.brand, 0.32)
    };
    let tile_active_border = if light {
        blend_argb(theme.surface, theme.brand, 0.40)
    } else {
        blend_argb(theme.surface, theme.brand, 0.50)
    };
    let tile_idle_border = if light {
        argb(255, 228, 230, 240)
    } else {
        argb(255, 62, 63, 82)
    };
    let badge_bg = if light {
        argb(255, 242, 243, 249)
    } else {
        argb(255, 46, 48, 64)
    };
    let badge_border = if light {
        argb(255, 226, 228, 238)
    } else {
        argb(255, 66, 68, 86)
    };
    let brand_text_col = argb_to_colorref(theme.brand_strong);
    let badge_text_col = if light { rgb(90, 96, 116) } else { rgb(180, 186, 206) };

    let mut text_cmds: Vec<MenuTextCmd> = Vec::with_capacity(hits.len() * 2);

    with_pargb_graphics(dib_bits as *mut u8, win_w, win_h, |gp| {
        // 1. 多层物理漫射投影（冷墨基底，自然落地无生硬灰框）
        let shadow_rgb = if light { (18u8, 20u8, 38u8) } else { (0u8, 0u8, 0u8) };
        let layers: [(f32, f32, u8); 4] = if light {
            [
                (10.0, 9.0, 9),
                (6.0, 5.5, 13),
                (3.0, 3.0, 16),
                (1.0, 1.2, 18),
            ]
        } else {
            [
                (11.0, 10.0, 26),
                (6.5, 6.0, 34),
                (3.2, 3.0, 40),
                (1.2, 1.2, 46),
            ]
        };
        for (spread_dp, dy_dp, a) in layers {
            let sp = dpf(spread_dp, dpi);
            let dy = dpf(dy_dp, dpi);
            fill_round_rect(
                gp,
                ox - sp,
                oy + dy - sp * 0.65,
                cw + sp * 2.0,
                ch + sp * 1.65,
                r_card + sp * 0.72,
                argb(a, shadow_rgb.0, shadow_rgb.1, shadow_rgb.2),
            );
        }

        // 2. 白瓷 / 深烟紫卡片主表面（全不透明，保证 DirectWrite 文字 100% 锐利）
        fill_round_rect(gp, ox, oy, cw, ch, r_card, theme.surface);

        // 3. 1px 柔和接触外环 + 顶部受光内棱
        let outer_ring = if light {
            argb(24, 22, 24, 42)
        } else {
            argb(30, 255, 255, 255)
        };
        let mut rpen: *mut GpPen = null_mut();
        GdipCreatePen1(outer_ring, 1.0, UnitPixel, &mut rpen);
        stroke_round_rect(gp, rpen, ox + 0.5, oy + 0.5, cw - 1.0, ch - 1.0, r_card);
        GdipDeletePen(rpen);

        let top_highlight = if light {
            argb(230, 255, 255, 255)
        } else {
            argb(28, 255, 255, 255)
        };
        let mut hpen: *mut GpPen = null_mut();
        GdipCreatePen1(top_highlight, 1.0, UnitPixel, &mut hpen);
        GdipDrawLine(gp, hpen, ox + r_card, oy + 1.2, ox + cw - r_card, oy + 1.2);
        GdipDeletePen(hpen);

        // 4. 极淡缩进分割线
        for &ly in &sep_ys {
            let mut pen: *mut GpPen = null_mut();
            GdipCreatePen1(theme.hairline, 1.0, UnitPixel, &mut pen);
            GdipDrawLine(
                gp,
                pen,
                ox + dp(14, dpi) as f32,
                oy + ly,
                ox + cw - dp(14, dpi) as f32,
                oy + ly,
            );
            GdipDeletePen(pen);
        }

        // 5. 平滑滑移的行悬停柔底（在各行间顺滑跟随）
        if hover_row_alpha > 0.02 {
            let is_danger_hover = match hover_key {
                Some(HitKey::Row(eidx)) => matches!(
                    entries.get(eidx),
                    Some(MenuEntry::Item { danger: true, .. })
                ),
                _ => false,
            };
            let base_hover = if is_danger_hover {
                danger_hover_bg
            } else {
                theme.hover_bg
            };
            let hover_col = with_alpha(base_hover, (hover_row_alpha.clamp(0.0, 1.0) * 255.0) as u8);
            let rx = ox + dp(8, dpi) as f32;
            let rw = cw - dp(16, dpi) as f32;
            let rh = dp(33, dpi) as f32;
            fill_round_rect(gp, rx, oy + hover_row_y, rw, rh, r_item, hover_col);
        }

        // 6. 渲染快捷状态格 & 菜单行
        for z in &hits {
            let r = RECT {
                left: z.rect.left + pad_x,
                top: z.rect.top + pad_top,
                right: z.rect.right + pad_x,
                bottom: z.rect.bottom + pad_top,
            };
            let is_hover = hover_key == Some(z.key);
            match z.key {
                HitKey::Tile(entry_idx, tile_idx) => {
                    let Some(MenuEntry::QuickRow(tiles)) = entries.get(entry_idx) else {
                        continue;
                    };
                    let Some(tile) = tiles.get(tile_idx) else {
                        continue;
                    };
                    let rw = (r.right - r.left) as f32;
                    let rh = (r.bottom - r.top) as f32;
                    let bg = if is_hover {
                        tile_hover_bg
                    } else if tile.active {
                        tile_active_bg
                    } else {
                        tile_idle_bg
                    };
                    fill_round_rect(gp, r.left as f32, r.top as f32, rw, rh, r_tile, bg);

                    let border_c = if tile.active || is_hover {
                        tile_active_border
                    } else {
                        tile_idle_border
                    };
                    let mut bpen: *mut GpPen = null_mut();
                    GdipCreatePen1(border_c, 1.0, UnitPixel, &mut bpen);
                    stroke_round_rect(
                        gp,
                        bpen,
                        r.left as f32 + 0.5,
                        r.top as f32 + 0.5,
                        (rw - 1.0).max(1.0),
                        (rh - 1.0).max(1.0),
                        r_tile,
                    );
                    GdipDeletePen(bpen);

                    let glyph_col = if tile.active { brand_text_col } else { theme.text };
                    let cap_col = if tile.active { brand_text_col } else { theme.text_dim };

                    let gr = RECT {
                        left: r.left,
                        top: r.top + dp(6, dpi),
                        right: r.right,
                        bottom: r.top + dp(28, dpi),
                    };
                    if tile.glyph == "。，" || tile.glyph == ".," {
                        draw_quick_punct_glyph(
                            gp,
                            gr,
                            dpi,
                            tile.glyph == "。，",
                            colorref_to_argb(glyph_col),
                        );
                    } else {
                        text_cmds.push(MenuTextCmd {
                            text: tile.glyph.clone(),
                            rect: gr,
                            color: glyph_col,
                            style: MenuTextStyle::TileGlyph,
                            align: MenuTextAlign::Center,
                        });
                    }

                    let cr = RECT {
                        left: r.left,
                        top: r.top + dp(27, dpi),
                        right: r.right,
                        bottom: r.bottom - dp(5, dpi),
                    };
                    text_cmds.push(MenuTextCmd {
                        text: tile.caption.clone(),
                        rect: cr,
                        color: cap_col,
                        style: MenuTextStyle::TileCap,
                        align: MenuTextAlign::Center,
                    });
                }
                HitKey::Row(entry_idx) => {
                    let Some(MenuEntry::Item {
                        label,
                        shortcut,
                        badge,
                        icon,
                        danger,
                        checked,
                        toggle,
                        live_dot,
                        ..
                    }) = entries.get(entry_idx)
                    else {
                        continue;
                    };

                    let icon_color = if *danger {
                        danger_argb
                    } else if *checked || *toggle == Some(true) || live_dot.is_some() || is_hover {
                        theme.brand_strong
                    } else {
                        icon_ink
                    };
                    let cx = (r.left + inner_pad) as f32 + icon_sz * 0.5;
                    let cy = (r.top + r.bottom) as f32 * 0.5;
                    draw_menu_icon(gp, *icon, cx, cy, icon_sz, icon_color);

                    let txt_color = if *danger { danger_text } else { theme.text };
                    let lr = RECT {
                        left: r.left + inner_pad + icon_col,
                        top: r.top,
                        right: r.right - inner_pad,
                        bottom: r.bottom,
                    };
                    text_cmds.push(MenuTextCmd {
                        text: label.clone(),
                        rect: lr,
                        color: txt_color,
                        style: if *checked && !*danger {
                            MenuTextStyle::LabelBold
                        } else {
                            MenuTextStyle::Label
                        },
                        align: MenuTextAlign::Left,
                    });

                    if let Some(on) = *toggle {
                        draw_mini_toggle(
                            gp,
                            (r.right - inner_pad) as f32,
                            cy,
                            dpi,
                            on,
                            light,
                            &theme,
                        );
                    } else if let Some(dot) = *live_dot {
                        let dcx = (r.right - inner_pad - dp(5, dpi)) as f32;
                        let (dot_col, halo_col) = match dot {
                            LiveDot::Recording => {
                                (argb(255, 239, 68, 68), argb(58, 239, 68, 68))
                            }
                            LiveDot::Accent => (theme.brand, with_alpha(theme.brand, 58)),
                        };
                        fill_dot(gp, dcx, cy, dpf(6.0, dpi), halo_col);
                        fill_dot(gp, dcx, cy, dpf(3.4, dpi), dot_col);
                    } else if let Some(ref btext) = badge {
                        let bh = dpf(19.0, dpi);
                        let bw = (dpf(14.0, dpi) + (btext.len() as f32) * dpf(6.2, dpi))
                            .clamp(dpf(38.0, dpi), dpf(74.0, dpi));
                        let bx = (r.right - inner_pad) as f32 - bw;
                        let by = cy - bh * 0.5;
                        fill_round_rect(gp, bx, by, bw, bh, bh * 0.5, badge_bg);
                        let mut bpen: *mut GpPen = null_mut();
                        GdipCreatePen1(badge_border, 1.0, UnitPixel, &mut bpen);
                        stroke_round_rect(gp, bpen, bx + 0.5, by + 0.5, bw - 1.0, bh - 1.0, bh * 0.5);
                        GdipDeletePen(bpen);
                        text_cmds.push(MenuTextCmd {
                            text: btext.clone(),
                            rect: RECT {
                                left: bx.round() as i32,
                                top: by.round() as i32,
                                right: (bx + bw).round() as i32,
                                bottom: (by + bh).round() as i32,
                            },
                            color: badge_text_col,
                            style: MenuTextStyle::Badge,
                            align: MenuTextAlign::Center,
                        });
                    } else if !shortcut.is_empty() {
                        let sr = RECT {
                            left: r.left + inner_pad + icon_col,
                            top: r.top,
                            right: r.right - inner_pad,
                            bottom: r.bottom,
                        };
                        text_cmds.push(MenuTextCmd {
                            text: shortcut.clone(),
                            rect: sr,
                            color: theme.text_faint,
                            style: MenuTextStyle::Shortcut,
                            align: MenuTextAlign::Right,
                        });
                    }
                }
            }
        }
    });

    GdiFlush();
    let _ = MENU_D2D.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = MenuD2dRenderer::create(dpi);
        }
        slot.as_mut()
            .is_some_and(|r| r.draw_all(mem_dc, win_w, win_h, dpi, &text_cmds))
    });
    GdiFlush();

    // 淡入上浮位移（4dp → 0dp）与整体透明度
    let slide_px = ((1.0 - open_progress) * dpf(4.5, dpi)).round() as i32;
    let dy_anim = if open_from_below { slide_px } else { -slide_px };
    let dst = POINT {
        x: card_screen_x - pad_x,
        y: card_screen_y - pad_top + dy_anim,
    };
    let size = SIZE {
        cx: win_w,
        cy: win_h,
    };
    let src = POINT { x: 0, y: 0 };
    let alpha_u8 = ((0.18 + 0.82 * open_progress).clamp(0.0, 1.0) * 255.0).round() as u8;
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER_U8,
        BlendFlags: 0,
        SourceConstantAlpha: alpha_u8,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    UpdateLayeredWindow(
        hwnd,
        screen_dc,
        &dst,
        &size,
        mem_dc,
        &src,
        0,
        &blend,
        ULW_ALPHA,
    );

    SelectObject(mem_dc, old_bmp);
    DeleteObject(dib as _);
    DeleteDC(mem_dc);
    ReleaseDC(null_mut(), screen_dc);
}

fn hit_test_entry(client_x: i32, client_y: i32) -> Option<(HitKey, u32, RECT)> {
    let g = rt().lock().unwrap();
    let lx = client_x - g.pad_x;
    let ly = client_y - g.pad_top;
    for z in &g.hits {
        if lx >= z.rect.left && lx <= z.rect.right && ly >= z.rect.top && ly <= z.rect.bottom {
            return Some((z.key, z.cmd_id, z.rect));
        }
    }
    None
}

unsafe extern "system" fn menu_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        WM_APP_SHOW_MENU => {
            layout_and_show(hwnd);
            0
        }
        WM_APP_HIDE_MENU => {
            hide_internal(hwnd);
            0
        }
        WM_SETCURSOR => {
            let has_hover = rt().lock().unwrap().hover_key.is_some();
            SetCursor(LoadCursorW(null_mut(), if has_hover { IDC_HAND } else { IDC_ARROW }));
            1
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let hit = hit_test_entry(x, y);
            let (changed, need_anim) = {
                let mut g = rt().lock().unwrap();
                let next_key = hit.map(|(k, _, _)| k);
                let c = g.hover_key != next_key;
                g.hover_key = next_key;
                match hit {
                    Some((HitKey::Row(_), _, rc)) => {
                        let ty = rc.top as f32;
                        if !g.hover_row_has_target || g.hover_row_alpha < 0.05 {
                            g.hover_row_y = ty;
                        }
                        g.hover_row_target_y = ty;
                        g.hover_row_has_target = true;
                        (c, true)
                    }
                    _ => {
                        let was = g.hover_row_has_target;
                        g.hover_row_has_target = false;
                        (c, was || g.hover_row_alpha > 0.02)
                    }
                }
            };
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut tme);
            if need_anim {
                ensure_anim_timer(hwnd);
            }
            if changed {
                render_layered_menu(hwnd);
            }
            0
        }
        WM_MOUSELEAVE => {
            let (changed, need_anim) = {
                let mut g = rt().lock().unwrap();
                let c = g.hover_key.is_some();
                g.hover_key = None;
                let was = g.hover_row_has_target;
                g.hover_row_has_target = false;
                (c, was || g.hover_row_alpha > 0.02)
            };
            if need_anim {
                ensure_anim_timer(hwnd);
            }
            if changed {
                render_layered_menu(hwnd);
            }
            0
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => 0,
        WM_LBUTTONUP => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let picked = hit_test_entry(x, y).map(|(_, id, _)| id);
            let cb = { rt().lock().unwrap().on_pick.clone() };
            hide_internal(hwnd);
            if let (Some(id), Some(f)) = (picked, cb) {
                f(id);
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_ANIM_ID {
                tick_animation(hwnd);
            } else if wparam == TIMER_DISMISS_ID {
                let ldown = (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0;
                let rdown = (GetAsyncKeyState(VK_RBUTTON as i32) as u16 & 0x8000) != 0;
                let edown = (GetAsyncKeyState(VK_ESCAPE as i32) as u16 & 0x8000) != 0;
                let (just_click, just_esc, card_rect) = {
                    let mut g = rt().lock().unwrap();
                    let jc = (ldown && !g.prev_lbtn_down) || (rdown && !g.prev_rbtn_down);
                    let je = edown && !g.prev_esc_down;
                    g.prev_lbtn_down = ldown;
                    g.prev_rbtn_down = rdown;
                    g.prev_esc_down = edown;
                    let cr = RECT {
                        left: g.card_screen_x,
                        top: g.card_screen_y,
                        right: g.card_screen_x + g.card_w,
                        bottom: g.card_screen_y + g.card_h,
                    };
                    (jc, je, cr)
                };
                if just_esc {
                    hide_internal(hwnd);
                } else if just_click {
                    let mut pt: POINT = std::mem::zeroed();
                    GetCursorPos(&mut pt);
                    let inside = pt.x >= card_rect.left
                        && pt.x <= card_rect.right
                        && pt.y >= card_rect.top
                        && pt.y <= card_rect.bottom;
                    if !inside {
                        hide_internal(hwnd);
                    }
                }
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taskbar_tray_anchors_10dp_above_bottom_taskbar_at_150_dpi() {
        let dpi = 144; // 150%
        let monitor = RECT {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1440,
        };
        let work = RECT {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1368,
        };
        let win_w = 360;
        let win_h = 560;
        // 点击右下角任务栏图标内（y=1412 落入任务栏内部）
        let (x, y, from_below) = compute_menu_position(
            MenuAnchor::TaskbarTray,
            POINT { x: 2420, y: 1412 },
            win_w,
            win_h,
            work,
            monitor,
            dpi,
        );
        assert!(from_below);
        assert_eq!(y, work.bottom - win_h - dp(10, dpi));
        assert_eq!(x, work.right - win_w - dp(12, dpi));
    }

    #[test]
    fn taskbar_tray_adapts_to_top_and_right_taskbars() {
        let monitor = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        // 顶部任务栏
        let work_top = RECT {
            left: 0,
            top: 48,
            right: 1920,
            bottom: 1080,
        };
        let (_, y_top, from_below) = compute_menu_position(
            MenuAnchor::TaskbarTray,
            POINT { x: 1760, y: 24 },
            240,
            360,
            work_top,
            monitor,
            96,
        );
        assert!(!from_below);
        assert_eq!(y_top, work_top.top + dp(10, 96));

        // 右侧任务栏
        let work_right = RECT {
            left: 0,
            top: 0,
            right: 1850,
            bottom: 1080,
        };
        let (x_right, _, _) = compute_menu_position(
            MenuAnchor::TaskbarTray,
            POINT { x: 1885, y: 920 },
            240,
            360,
            work_right,
            monitor,
            96,
        );
        assert_eq!(x_right, work_right.right - 240 - dp(10, 96));
    }

    #[test]
    fn toolbar_anchor_aligns_right_above_and_flips_below_when_near_top() {
        let monitor = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        };
        // 工具栏停在右下角 -> 菜单右对齐工具栏右缘、贴其正上方 8dp
        let tb_bottom_right = RECT {
            left: 1640,
            top: 960,
            right: 1890,
            bottom: 998,
        };
        let (x1, y1, from_below1) = compute_menu_position(
            MenuAnchor::Toolbar {
                rect: tb_bottom_right,
            },
            POINT { x: 1660, y: 979 },
            240,
            360,
            work,
            monitor,
            96,
        );
        assert!(from_below1);
        assert_eq!(x1, tb_bottom_right.right - 240);
        assert_eq!(y1, tb_bottom_right.top - 360 - dp(8, 96));

        // 工具栏拖到左上角贴顶 -> 自动翻到工具栏正下方 8dp 且左对齐
        let tb_top_left = RECT {
            left: 24,
            top: 16,
            right: 260,
            bottom: 54,
        };
        let (x2, y2, from_below2) = compute_menu_position(
            MenuAnchor::Toolbar { rect: tb_top_left },
            POINT { x: 40, y: 35 },
            240,
            360,
            work,
            monitor,
            96,
        );
        assert!(!from_below2);
        assert_eq!(x2, tb_top_left.left);
        assert_eq!(y2, tb_top_left.bottom + dp(8, 96));
    }
}
