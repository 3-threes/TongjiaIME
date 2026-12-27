//! 桐家输入法 · Win11 极简白瓷自绘弹出菜单
//! - 同时服务于「右下角任务栏图标右键菜单」「悬浮工具栏菜单」与「候选窗右键菜单」
//! - 全程 WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW（绝不抢焦点）
//! - 32bpp 预乘 Alpha (PARGB) 柔和物理投影 + 12dp 精致圆角 + DirectWrite 锐利绘字
//! - Per-Monitor v2 物理坐标精准锚定：任务栏四向自适应固定停靠外沿 10dp，工具栏按外框上下/左右对齐
//! - 零多余动画、零花哨选色：顶部 3 联格保持纯净中性浅底深字，即点即出、干脆利落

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
    LoadCursorW, PostMessageW, RegisterClassW, SetCursor, SetTimer, SetWindowPos, ShowWindow,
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

const SHADOW_PAD_X_DP: f32 = 7.0;
const SHADOW_PAD_TOP_DP: f32 = 5.0;
const SHADOW_PAD_BOTTOM_DP: f32 = 8.0;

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
    #[allow(dead_code)]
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
    /// 上一次由外部点击关闭菜单的时刻（用于工具栏 Logo 二次点击时直接收起而不重开）
    last_dismiss_at: Option<Instant>,
    hover_key: Option<HitKey>,
    dpi: u32,
    accent: u8,
    light: bool,
    card_w: i32,
    card_h: i32,
    pad_x: i32,
    pad_top: i32,
    pad_bottom: i32,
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
            last_dismiss_at: None,
            hover_key: None,
            dpi: 96,
            accent: 0,
            light: true,
            card_w: 236,
            card_h: 200,
            pad_x: 14,
            pad_top: 10,
            pad_bottom: 18,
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
fn with_alpha(c: u32, alpha: u8) -> u32 {
    (c & 0x00FF_FFFF) | ((alpha as u32) << 24)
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

/// 必须在主 UI 线程初始化一次，创建隐藏的自绘弹出菜单窗口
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

/// 判断菜单当前是否可见，或在最近 `within_ms` 毫秒内刚因外部点击（例如再点一次工具栏 Logo）关闭
pub(crate) fn is_visible_or_just_dismissed(within_ms: u128) -> bool {
    let mut g = rt().lock().unwrap();
    if g.visible {
        return true;
    }
    if let Some(t) = g.last_dismiss_at {
        if t.elapsed().as_millis() <= within_ms {
            g.last_dismiss_at = None;
            return true;
        }
    }
    false
}

/// 线程安全弹出自定义菜单
pub(crate) fn show_popup_menu(req: MenuRequest) {
    let hwnd = {
        let mut guard = rt().lock().unwrap();
        let h = guard.hwnd;
        guard.last_dismiss_at = None;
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

unsafe fn draw_menu_icon(g: *mut GpGraphics, icon: MenuIcon, cx: f32, cy: f32, s: f32, color: u32) {
    if icon == MenuIcon::None {
        return;
    }
    let mut pen: *mut GpPen = null_mut();
    let stroke = (s * 0.112).clamp(1.35, 1.9);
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
            let w = s * 0.84;
            let h = s * 0.44;
            stroke_round_rect(g, pen, cx - w * 0.5, cy - h * 0.5, w, h, s * 0.14);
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
            let ro = s * 0.36;
            GdipDrawEllipse(g, pen, cx - ro, cy - ro, ro * 2.0, ro * 2.0);
            fill_dot(g, cx, cy, (s * 0.15).max(1.8), color);
        }
        MenuIcon::Subtitle => {
            let w = s * 0.82;
            let h = s * 0.62;
            stroke_round_rect(g, pen, cx - w * 0.5, cy - h * 0.5, w, h, s * 0.15);
            GdipDrawLine(g, pen, cx - s * 0.23, cy - s * 0.04, cx + s * 0.03, cy - s * 0.04);
            GdipDrawLine(g, pen, cx + s * 0.13, cy - s * 0.04, cx + s * 0.24, cy - s * 0.04);
            GdipDrawLine(g, pen, cx - s * 0.23, cy + s * 0.14, cx - s * 0.10, cy + s * 0.14);
            GdipDrawLine(g, pen, cx + s * 0.01, cy + s * 0.14, cx + s * 0.24, cy + s * 0.14);
        }
        MenuIcon::Panel => {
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

/// 纯函数定位引擎：根据锚点类型、物理工作区与显示器矩形计算卡片左上角 `(card_x, card_y)` 与方向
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
                    (x, (anchor_pt.y + gap).clamp(cy_min, cy_max), false)
                }
            } else {
                let below = anchor_pt.y + dp(4, dpi);
                if below + win_h <= work.bottom - margin {
                    (x, below.clamp(cy_min, cy_max), false)
                } else {
                    (
                        x,
                        (anchor_pt.y - win_h - dp(4, dpi)).clamp(cy_min, cy_max),
                        true,
                    )
                }
            }
        }
    }
}

unsafe fn resolve_taskbar_physical_point(fallback_x: i32, fallback_y: i32) -> POINT {
    let mut cur = POINT { x: 0, y: 0 };
    if GetCursorPos(&mut cur) != 0 {
        return cur;
    }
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
        (
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1032,
            },
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
        )
    };

    let (card_x, card_y, _) =
        compute_menu_position(req.anchor, anchor_pt, card_w, card_h, work, monitor, dpi);

    let sh_pad_x = dpf(SHADOW_PAD_X_DP, dpi).ceil() as i32;
    let sh_pad_top = dpf(SHADOW_PAD_TOP_DP, dpi).ceil() as i32;
    let sh_pad_bottom = dpf(SHADOW_PAD_BOTTOM_DP, dpi).ceil() as i32;

    {
        let mut g = rt().lock().unwrap();
        g.visible = true;
        g.last_dismiss_at = None;
        g.hover_key = None;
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
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
    );
    SetTimer(hwnd, TIMER_DISMISS_ID, 28, None);
}

unsafe fn hide_internal(hwnd: HWND, record_outside_dismiss: bool) {
    KillTimer(hwnd, TIMER_DISMISS_ID);
    {
        let mut g = rt().lock().unwrap();
        g.visible = false;
        g.hover_key = None;
        g.on_pick = None;
        g.last_dismiss_at = if record_outside_dismiss {
            Some(Instant::now())
        } else {
            None
        };
    }
    ShowWindow(hwnd, SW_HIDE);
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
        entries,
        hits,
        sep_ys,
    ) = {
        let g = rt().lock().unwrap();
        if !g.visible {
            return;
        }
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
    let r_card = dpf(12.0, dpi);
    let r_item = dpf(8.0, dpi);
    let r_tile = dpf(10.0, dpi);
    let inner_pad = dp(10, dpi);
    let icon_col = dp(24, dpi);
    let icon_sz = dpf(14.5, dpi);

    // 统一克制中性配色（顶部 3 联格与菜单行不切换彩色选色，保持纯粹干净的高对比深墨字）
    let icon_ink = if light {
        argb(255, 36, 39, 54)
    } else {
        argb(255, 228, 230, 242)
    };
    let neutral_hover_bg = if light {
        argb(255, 241, 242, 247)
    } else {
        argb(255, 48, 49, 64)
    };
    let danger_text = if light { rgb(198, 46, 66) } else { rgb(255, 134, 148) };
    let danger_argb = if light { argb(255, 198, 46, 66) } else { argb(255, 255, 134, 148) };
    let danger_hover_bg = if light { argb(255, 253, 236, 238) } else { argb(255, 76, 42, 50) };

    // 顶部 3 联格：固定纯净浅灰白底 + 淡灰细边，无彩色选色切换（与用户确认图一一致）
    let tile_bg = if light {
        argb(255, 245, 246, 250)
    } else {
        argb(255, 43, 44, 58)
    };
    let tile_hover_bg = if light {
        argb(255, 237, 239, 246)
    } else {
        argb(255, 53, 55, 72)
    };
    let tile_border = if light {
        argb(255, 229, 231, 240)
    } else {
        argb(255, 62, 64, 82)
    };
    let badge_bg = if light {
        argb(255, 243, 244, 249)
    } else {
        argb(255, 46, 48, 64)
    };
    let badge_border = if light {
        argb(255, 228, 230, 239)
    } else {
        argb(255, 66, 68, 86)
    };
    let badge_text_col = if light { rgb(90, 96, 116) } else { rgb(180, 186, 206) };

    let mut text_cmds: Vec<MenuTextCmd> = Vec::with_capacity(hits.len() * 2);

    with_pargb_graphics(dib_bits as *mut u8, win_w, win_h, |gp| {
        // 1. 贴身轻柔物理投影（6 步平滑衰减，总扩散仅 3.4dp，干净无灰圈）
        let shadow_rgb = if light { (18u8, 20u8, 38u8) } else { (0u8, 0u8, 0u8) };
        let layers: [(f32, f32, u8); 6] = if light {
            [
                (3.4, 2.8, 3),
                (2.6, 2.2, 4),
                (1.9, 1.6, 5),
                (1.3, 1.1, 6),
                (0.7, 0.7, 7),
                (0.3, 0.4, 8),
            ]
        } else {
            [
                (4.0, 3.2, 8),
                (3.0, 2.5, 11),
                (2.2, 1.8, 14),
                (1.4, 1.2, 17),
                (0.8, 0.8, 20),
                (0.3, 0.4, 22),
            ]
        };
        for (spread_dp, dy_dp, a) in layers {
            let sp = dpf(spread_dp, dpi);
            let dy = dpf(dy_dp, dpi);
            fill_round_rect(
                gp,
                ox - sp,
                oy + dy - sp * 0.55,
                cw + sp * 2.0,
                ch + sp * 1.55,
                r_card + sp * 0.55,
                argb(a, shadow_rgb.0, shadow_rgb.1, shadow_rgb.2),
            );
        }

        // 2. 卡片实底 + 1px 细腻外接触环
        fill_round_rect(gp, ox, oy, cw, ch, r_card, theme.surface);
        let outer_ring = if light {
            argb(24, 22, 24, 42)
        } else {
            argb(30, 255, 255, 255)
        };
        let mut rpen: *mut GpPen = null_mut();
        GdipCreatePen1(outer_ring, 1.0, UnitPixel, &mut rpen);
        stroke_round_rect(gp, rpen, ox + 0.5, oy + 0.5, cw - 1.0, ch - 1.0, r_card);
        GdipDeletePen(rpen);

        // 3. 缩进分割线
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

        // 4. 渲染顶部 3 联格与菜单行（直接静止无滑移、无花哨选色）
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
                    let bg = if is_hover { tile_hover_bg } else { tile_bg };
                    fill_round_rect(gp, r.left as f32, r.top as f32, rw, rh, r_tile, bg);

                    let mut bpen: *mut GpPen = null_mut();
                    GdipCreatePen1(tile_border, 1.0, UnitPixel, &mut bpen);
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

                    let glyph_col = theme.text;
                    let cap_col = theme.text_dim;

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

                    if is_hover {
                        let hbg = if *danger {
                            danger_hover_bg
                        } else {
                            neutral_hover_bg
                        };
                        fill_round_rect(
                            gp,
                            r.left as f32,
                            r.top as f32,
                            (r.right - r.left) as f32,
                            (r.bottom - r.top) as f32,
                            r_item,
                            hbg,
                        );
                    }

                    let icon_color = if *danger { danger_argb } else { icon_ink };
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
                        stroke_round_rect(
                            gp,
                            bpen,
                            bx + 0.5,
                            by + 0.5,
                            bw - 1.0,
                            bh - 1.0,
                            bh * 0.5,
                        );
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

    let dst = POINT {
        x: card_screen_x - pad_x,
        y: card_screen_y - pad_top,
    };
    let size = SIZE {
        cx: win_w,
        cy: win_h,
    };
    let src = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER_U8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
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

fn hit_test_entry(client_x: i32, client_y: i32) -> Option<(HitKey, u32)> {
    let g = rt().lock().unwrap();
    let lx = client_x - g.pad_x;
    let ly = client_y - g.pad_top;
    for z in &g.hits {
        if lx >= z.rect.left && lx <= z.rect.right && ly >= z.rect.top && ly <= z.rect.bottom {
            return Some((z.key, z.cmd_id));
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
            hide_internal(hwnd, false);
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
            let next_key = hit_test_entry(x, y).map(|(k, _)| k);
            let changed = {
                let mut g = rt().lock().unwrap();
                let c = g.hover_key != next_key;
                g.hover_key = next_key;
                c
            };
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut tme);
            if changed {
                render_layered_menu(hwnd);
            }
            0
        }
        WM_MOUSELEAVE => {
            let changed = {
                let mut g = rt().lock().unwrap();
                let c = g.hover_key.is_some();
                g.hover_key = None;
                c
            };
            if changed {
                render_layered_menu(hwnd);
            }
            0
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => 0,
        WM_LBUTTONUP => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let picked = hit_test_entry(x, y).map(|(_, id)| id);
            let cb = { rt().lock().unwrap().on_pick.clone() };
            hide_internal(hwnd, false);
            if let (Some(id), Some(f)) = (picked, cb) {
                f(id);
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_DISMISS_ID {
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
                    hide_internal(hwnd, false);
                } else if just_click {
                    let mut pt: POINT = std::mem::zeroed();
                    GetCursorPos(&mut pt);
                    let inside = pt.x >= card_rect.left
                        && pt.x <= card_rect.right
                        && pt.y >= card_rect.top
                        && pt.y <= card_rect.bottom;
                    if !inside {
                        hide_internal(hwnd, true);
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
        let dpi = 144;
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
