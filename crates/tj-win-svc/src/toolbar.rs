//! 桐家输入法 · Win11 极简精致小圆角悬浮工具栏
//! - 全程 WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW（绝不抢焦点）
//! - 32bpp 预乘 Alpha (PARGB) 柔和投影 + 7dp 精致小圆角矩形 + DirectWrite 锐利绘字
//! - 布局：无底框纯净品牌 Logo · 语音 · 输入板 · 剪贴板 · 设置 · 中/英（等距紧凑、无多余分割线）
//! - 零多余动画、零花哨选色；支持左键拖动并持久化位置，点击 Logo 开关菜单（再点即关）

use crate::{argb, dp, dpf, rgb, to_wide, Theme};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, OnceLock};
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
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::HDC as WinHdc;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC,
    GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, ReleaseDC, SelectObject, AC_SRC_ALPHA,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HDC, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
};
use windows_sys::Win32::Graphics::GdiPlus::{
    FillModeAlternate, GdipAddPathArc, GdipAddPathBezier, GdipAddPathLine, GdipClosePathFigure,
    GdipCreateBitmapFromScan0, GdipCreatePath, GdipCreatePen1, GdipCreateSolidFill,
    GdipDeleteBrush, GdipDeleteGraphics, GdipDeletePath, GdipDeletePen, GdipDisposeImage,
    GdipDrawArc, GdipDrawEllipse, GdipDrawLine, GdipDrawPath, GdipFillEllipse, GdipFillPath,
    GdipGetImageGraphicsContext, GdipSetPenEndCap, GdipSetPenLineJoin, GdipSetPenStartCap,
    GdipSetSmoothingMode, GdipStartPathFigure, GpBitmap, GpBrush, GpGraphics, GpImage, GpPath,
    GpPen, GpSolidFill, LineCapRound, LineJoinRound, SmoothingModeAntiAlias, UnitPixel,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetCursorPos, LoadCursorW, PostMessageW, RegisterClassW,
    SetCursor, SetWindowPos, ShowWindow, UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST,
    IDC_ARROW, IDC_HAND, IDC_SIZEALL, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_APP, WM_CAPTURECHANGED, WM_ERASEBKGND,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_SETCURSOR, WNDCLASSW, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E_200B;
const AC_SRC_OVER_U8: u8 = 0;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_APP_SYNC_TOOLBAR: u32 = WM_APP + 31;

/// 极致贴身微接触投影外边距（dp）
const SHADOW_PAD_X_DP: f32 = 5.0;
const SHADOW_PAD_TOP_DP: f32 = 3.0;
const SHADOW_PAD_BOTTOM_DP: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ToolbarAction {
    OpenMenu,
    Voice,
    InputPanel,
    Clipboard,
    Settings,
    ToggleChinese,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ToolbarState {
    pub visible: bool,
    pub chinese: bool,
    pub voice_recording: bool,
    pub accent: u8,
    pub light: bool,
    pub saved_pos: Option<(i32, i32)>,
}

impl Default for ToolbarState {
    fn default() -> Self {
        Self {
            visible: true,
            chinese: true,
            voice_recording: false,
            accent: 0,
            light: true,
            saved_pos: None,
        }
    }
}

#[derive(Clone, Copy)]
struct BtnSlot {
    action: ToolbarAction,
    /// 可见卡片内部局部坐标（不含外围阴影边距）
    rect: RECT,
}

type ActionCallback = Arc<dyn Fn(ToolbarAction, i32, i32) + Send + Sync>;
type PosSavedCallback = Arc<dyn Fn(i32, i32) + Send + Sync>;

struct ToolbarRuntime {
    hwnd: isize,
    state: ToolbarState,
    pending_state: Option<ToolbarState>,
    shown: bool,
    positioned: bool,
    dpi: u32,
    card_w: i32,
    card_h: i32,
    pad_x: i32,
    pad_top: i32,
    pad_bottom: i32,
    card_screen_x: i32,
    card_screen_y: i32,
    slots: Vec<BtnSlot>,
    hover_idx: Option<usize>,
    press_idx: Option<usize>,
    lbtn_down: bool,
    dragging: bool,
    drag_start_pt: POINT,
    drag_start_card_x: i32,
    drag_start_card_y: i32,
    on_action: Option<ActionCallback>,
    on_pos_saved: Option<PosSavedCallback>,
}

impl Default for ToolbarRuntime {
    fn default() -> Self {
        Self {
            hwnd: 0,
            state: ToolbarState::default(),
            pending_state: None,
            shown: false,
            positioned: false,
            dpi: 96,
            card_w: 200,
            card_h: 36,
            pad_x: 0,
            pad_top: 0,
            pad_bottom: 0,
            card_screen_x: 0,
            card_screen_y: 0,
            slots: Vec::new(),
            hover_idx: None,
            press_idx: None,
            lbtn_down: false,
            dragging: false,
            drag_start_pt: POINT { x: 0, y: 0 },
            drag_start_card_x: 0,
            drag_start_card_y: 0,
            on_action: None,
            on_pos_saved: None,
        }
    }
}

static TOOLBAR_RT: OnceLock<Mutex<ToolbarRuntime>> = OnceLock::new();

fn rt() -> &'static Mutex<ToolbarRuntime> {
    TOOLBAR_RT.get_or_init(|| Mutex::new(ToolbarRuntime::default()))
}

struct ToolbarD2dRenderer {
    _d2d_factory: ID2D1Factory,
    dc_target: ID2D1DCRenderTarget,
    dw_factory: IDWriteFactory,
    dpi: u32,
    f_mode: IDWriteTextFormat,
}

thread_local! {
    static TOOLBAR_D2D: RefCell<Option<ToolbarD2dRenderer>> = const { RefCell::new(None) };
}

impl ToolbarD2dRenderer {
    unsafe fn make_mode_fmt(dw: &IDWriteFactory, dpi: u32) -> Option<IDWriteTextFormat> {
        let face = to_wide("Microsoft YaHei UI");
        let locale = to_wide("zh-CN");
        let fmt = dw
            .CreateTextFormat(
                WinPcwstr(face.as_ptr()),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                dpf(13.5, dpi).max(9.5),
                WinPcwstr(locale.as_ptr()),
            )
            .ok()?;
        let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        Some(fmt)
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
        let f_mode = Self::make_mode_fmt(&dw_factory, dpi)?;
        Some(Self {
            _d2d_factory: d2d_factory,
            dc_target,
            dw_factory,
            dpi,
            f_mode,
        })
    }

    unsafe fn draw_mode_text(
        &mut self,
        mem_dc: HDC,
        w: i32,
        h: i32,
        dpi: u32,
        text: &str,
        rc: D2D_RECT_F,
        color: COLORREF,
    ) -> bool {
        if self.dpi != dpi {
            if let Some(f) = Self::make_mode_fmt(&self.dw_factory, dpi) {
                self.f_mode = f;
                self.dpi = dpi;
            }
        }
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
        let r = (color & 0xFF) as f32 / 255.0;
        let g = ((color >> 8) & 0xFF) as f32 / 255.0;
        let b = ((color >> 16) & 0xFF) as f32 / 255.0;
        if let Ok(brush) = self
            .dc_target
            .CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a: 1.0 }, None)
        {
            let wide: Vec<u16> = text.encode_utf16().collect();
            self.dc_target.DrawText(
                &wide,
                &self.f_mode,
                &rc,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        self.dc_target.EndDraw(None, None).is_ok()
    }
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

/// 返回悬浮工具栏当前可见卡片在屏幕上的物理矩形（不含阴影透明边距），供弹出菜单精准对齐
pub(crate) fn current_toolbar_content_rect() -> Option<RECT> {
    let g = rt().lock().unwrap();
    if !g.shown || !g.positioned {
        return None;
    }
    Some(RECT {
        left: g.card_screen_x,
        top: g.card_screen_y,
        right: g.card_screen_x + g.card_w,
        bottom: g.card_screen_y + g.card_h,
    })
}

/// 必须在主 UI 线程初始化一次，创建悬浮工具栏窗口
pub(crate) unsafe fn init_toolbar_window(
    on_action: ActionCallback,
    on_pos_saved: PosSavedCallback,
) {
    let hinst = GetModuleHandleW(null());
    let cls = to_wide("TongjiaFloatingToolbarV3");
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(toolbar_wnd_proc),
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
        to_wide("TongjiaToolbar").as_ptr(),
        WS_POPUP | WS_CLIPSIBLINGS,
        0,
        0,
        224,
        58,
        null_mut(),
        null_mut(),
        hinst,
        null_mut(),
    );
    if !hwnd.is_null() {
        let mut g = rt().lock().unwrap();
        g.hwnd = hwnd as isize;
        g.on_action = Some(on_action);
        g.on_pos_saved = Some(on_pos_saved);
    }
}

/// 线程安全同步悬浮工具栏状态与显隐（可在任意后台线程调用）
pub(crate) fn sync_toolbar(state: ToolbarState) {
    let hwnd = {
        let mut g = rt().lock().unwrap();
        if g.hwnd == 0 {
            return;
        }
        g.pending_state = Some(state);
        g.hwnd
    };
    unsafe {
        PostMessageW(hwnd as HWND, WM_APP_SYNC_TOOLBAR, 0, 0);
    }
}

/// 极简等距 6 槽布局（对齐轻巧矩形比例：200 × 36 dp，无分割竖线）
fn compute_layout(dpi: u32) -> (i32, i32, Vec<BtnSlot>) {
    let pad_x = dp(5, dpi);
    let pad_y = dp(3, dpi);
    let slot_w = dp(30, dpi);
    let slot_h = dp(30, dpi);
    let gap = dp(2, dpi);

    let mut x = pad_x;
    let top = pad_y;
    let bottom = pad_y + slot_h;
    let mut slots = Vec::with_capacity(6);

    for (i, action) in [
        ToolbarAction::OpenMenu,
        ToolbarAction::Voice,
        ToolbarAction::InputPanel,
        ToolbarAction::Clipboard,
        ToolbarAction::Settings,
        ToolbarAction::ToggleChinese,
    ]
    .into_iter()
    .enumerate()
    {
        if i > 0 {
            x += gap;
        }
        slots.push(BtnSlot {
            action,
            rect: RECT {
                left: x,
                top,
                right: x + slot_w,
                bottom,
            },
        });
        x += slot_w;
    }

    let card_w = x + pad_x;
    let card_h = pad_y * 2 + slot_h;
    (card_w, card_h, slots)
}

unsafe fn monitor_work_and_dpi(pt: Option<POINT>, hwnd: HWND) -> (RECT, u32) {
    let mon = if let Some(p) = pt {
        MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST)
    } else {
        let m = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
        if m.is_null() {
            MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)
        } else {
            m
        }
    };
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
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    let work = if !mon.is_null() && GetMonitorInfoW(mon, &mut mi) != 0 {
        mi.rcWork
    } else {
        RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        }
    };
    (work, dpi)
}

fn clamp_to_work(x: i32, y: i32, w: i32, h: i32, work: RECT, dpi: u32) -> (i32, i32) {
    let margin = dp(10, dpi);
    let min_x = work.left + margin;
    let max_x = (work.right - w - margin).max(min_x);
    let min_y = work.top + margin;
    let max_y = (work.bottom - h - margin).max(min_y);
    (x.clamp(min_x, max_x), y.clamp(min_y, max_y))
}

unsafe fn apply_pending_state(hwnd: HWND) {
    let next = {
        let mut g = rt().lock().unwrap();
        g.pending_state.take()
    };
    let Some(next) = next else {
        return;
    };

    if !next.visible {
        {
            let mut g = rt().lock().unwrap();
            g.state = next;
            g.shown = false;
            g.hover_idx = None;
            g.press_idx = None;
            g.lbtn_down = false;
            g.dragging = false;
        }
        ShowWindow(hwnd, SW_HIDE);
        return;
    }

    let (need_show, need_position, cur_x, cur_y, cur_w, cur_h) = {
        let g = rt().lock().unwrap();
        if g.shown && g.positioned && g.state == next {
            return;
        }
        (
            !g.shown,
            !g.positioned,
            g.card_screen_x,
            g.card_screen_y,
            g.card_w,
            g.card_h,
        )
    };

    let probe_pt = if need_position {
        next.saved_pos.map(|(x, y)| POINT { x, y })
    } else {
        Some(POINT {
            x: cur_x + cur_w / 2,
            y: cur_y + cur_h / 2,
        })
    };
    let (work, dpi) = monitor_work_and_dpi(probe_pt, hwnd);
    let (card_w, card_h, slots) = compute_layout(dpi);

    let (pos_x, pos_y) = if need_position {
        let (rx, ry) = next.saved_pos.unwrap_or_else(|| {
            let dx = work.right - card_w - dp(20, dpi);
            let dy = work.bottom - card_h - dp(18, dpi);
            (dx, dy)
        });
        clamp_to_work(rx, ry, card_w, card_h, work, dpi)
    } else {
        clamp_to_work(cur_x, cur_y, card_w, card_h, work, dpi)
    };

    let pad_x = dpf(SHADOW_PAD_X_DP, dpi).ceil() as i32;
    let pad_top = dpf(SHADOW_PAD_TOP_DP, dpi).ceil() as i32;
    let pad_bottom = dpf(SHADOW_PAD_BOTTOM_DP, dpi).ceil() as i32;

    {
        let mut g = rt().lock().unwrap();
        g.state = next;
        g.dpi = dpi;
        g.card_w = card_w;
        g.card_h = card_h;
        g.pad_x = pad_x;
        g.pad_top = pad_top;
        g.pad_bottom = pad_bottom;
        g.card_screen_x = pos_x;
        g.card_screen_y = pos_y;
        g.slots = slots;
        g.positioned = true;
        g.shown = true;
    }

    render_layered_toolbar(hwnd);
    if need_show {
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
    }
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

/// 纯净无底框桐家品牌图形（按官方 viewBox 128×128 矢量路径直接绘色，清爽干练）
unsafe fn draw_tongjia_logo_bare(g: *mut GpGraphics, cx: f32, cy: f32, sz: f32, color: u32) {
    let ox = cx - sz * 0.5;
    let oy = cy - sz * 0.5;
    let s = sz / 128.0;
    let px = |u: f32| ox + u * s;
    let py = |v: f32| oy + v * s;

    let mut path: *mut GpPath = null_mut();
    GdipCreatePath(FillModeAlternate, &mut path);

    GdipStartPathFigure(path);
    GdipAddPathLine(path, px(21.0), py(33.0), px(62.0), py(33.0));
    GdipAddPathBezier(
        path,
        px(62.0), py(33.0),
        px(71.5), py(33.0),
        px(78.0), py(39.5),
        px(78.0), py(49.0),
    );
    GdipAddPathLine(path, px(78.0), py(49.0), px(78.0), py(95.0));
    GdipAddPathBezier(
        path,
        px(78.0), py(95.0),
        px(78.0), py(100.8),
        px(73.3), py(105.5),
        px(67.5), py(105.5),
    );
    GdipAddPathBezier(
        path,
        px(67.5), py(105.5),
        px(61.7), py(105.5),
        px(57.0), py(100.8),
        px(57.0), py(95.0),
    );
    GdipAddPathLine(path, px(57.0), py(95.0), px(57.0), py(60.0));
    GdipAddPathBezier(
        path,
        px(57.0), py(60.0),
        px(57.0), py(55.6),
        px(53.8), py(53.0),
        px(49.5), py(53.0),
    );
    GdipAddPathLine(path, px(49.5), py(53.0), px(21.0), py(53.0));
    GdipAddPathBezier(
        path,
        px(21.0), py(53.0),
        px(15.2), py(53.0),
        px(10.5), py(48.3),
        px(10.5), py(42.5),
    );
    GdipAddPathBezier(
        path,
        px(10.5), py(42.5),
        px(10.5), py(36.7),
        px(15.2), py(33.0),
        px(21.0), py(33.0),
    );
    GdipClosePathFigure(path);

    GdipStartPathFigure(path);
    GdipAddPathBezier(
        path,
        px(83.0), py(68.0),
        px(78.0), py(58.0),
        px(83.5), py(39.0),
        px(102.0), py(31.0),
    );
    GdipAddPathBezier(
        path,
        px(102.0), py(31.0),
        px(111.0), py(27.5),
        px(116.5), py(29.0),
        px(116.8), py(34.5),
    );
    GdipAddPathBezier(
        path,
        px(116.8), py(34.5),
        px(117.5), py(48.5),
        px(110.5), py(65.0),
        px(95.5), py(70.0),
    );
    GdipAddPathBezier(
        path,
        px(95.5), py(70.0),
        px(89.0), py(72.0),
        px(85.2), py(71.5),
        px(83.0), py(68.0),
    );
    GdipClosePathFigure(path);

    let mut brush: *mut GpSolidFill = null_mut();
    GdipCreateSolidFill(color, &mut brush);
    GdipFillPath(g, brush as *mut GpBrush, path);
    GdipDeleteBrush(brush as *mut GpBrush);
    GdipDeletePath(path);
}

/// 精致纤细深黑线性图标（16dp，对齐轻巧现代桌面风格）
unsafe fn draw_tool_icon(
    g: *mut GpGraphics,
    action: ToolbarAction,
    cx: f32,
    cy: f32,
    s: f32,
    color: u32,
) {
    let mut pen: *mut GpPen = null_mut();
    let stroke = (s * 0.095).clamp(1.3, 1.8);
    GdipCreatePen1(color, stroke, UnitPixel, &mut pen);
    GdipSetPenStartCap(pen, LineCapRound);
    GdipSetPenEndCap(pen, LineCapRound);
    GdipSetPenLineJoin(pen, LineJoinRound);

    match action {
        ToolbarAction::Voice => {
            let mw = s * 0.30;
            let mh = s * 0.48;
            stroke_round_rect(g, pen, cx - mw * 0.5, cy - s * 0.39, mw, mh, mw * 0.5);
            let ar = s * 0.29;
            GdipDrawArc(g, pen, cx - ar, cy - s * 0.25, ar * 2.0, ar * 1.85, 10.0, 160.0);
            GdipDrawLine(g, pen, cx, cy + s * 0.25, cx, cy + s * 0.39);
            GdipDrawLine(g, pen, cx - s * 0.16, cy + s * 0.39, cx + s * 0.16, cy + s * 0.39);
        }
        ToolbarAction::InputPanel => {
            let w = s * 0.80;
            let h = s * 0.72;
            stroke_round_rect(g, pen, cx - w * 0.5, cy - h * 0.5, w, h, s * 0.16);
            GdipDrawLine(g, pen, cx - s * 0.21, cy - s * 0.12, cx + s * 0.21, cy - s * 0.12);
            GdipDrawLine(g, pen, cx - s * 0.21, cy + s * 0.12, cx + s * 0.02, cy + s * 0.12);
            fill_dot(g, cx + s * 0.18, cy + s * 0.12, (s * 0.072).max(1.05), color);
        }
        ToolbarAction::Clipboard => {
            let w = s * 0.64;
            let h = s * 0.72;
            stroke_round_rect(g, pen, cx - w * 0.5, cy - h * 0.42, w, h, s * 0.14);
            let cw = s * 0.30;
            let ch = s * 0.16;
            stroke_round_rect(g, pen, cx - cw * 0.5, cy - h * 0.52, cw, ch, s * 0.07);
            GdipDrawLine(g, pen, cx - s * 0.14, cy + s * 0.01, cx + s * 0.14, cy + s * 0.01);
            GdipDrawLine(g, pen, cx - s * 0.14, cy + s * 0.19, cx + s * 0.08, cy + s * 0.19);
        }
        ToolbarAction::Settings => {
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
        _ => {}
    }

    GdipDeletePen(pen);
}

unsafe fn render_layered_toolbar(hwnd: HWND) {
    let (
        dpi,
        state,
        card_w,
        card_h,
        pad_x,
        pad_top,
        pad_bottom,
        card_screen_x,
        card_screen_y,
        slots,
        hover_idx,
        press_idx,
    ) = {
        let g = rt().lock().unwrap();
        if !g.shown {
            return;
        }
        (
            g.dpi.max(96),
            g.state.clone(),
            g.card_w,
            g.card_h,
            g.pad_x,
            g.pad_top,
            g.pad_bottom,
            g.card_screen_x,
            g.card_screen_y,
            g.slots.clone(),
            g.hover_idx,
            g.press_idx,
        )
    };

    let win_w = (card_w + pad_x * 2).max(1);
    let win_h = (card_h + pad_top + pad_bottom).max(1);
    let theme = Theme::for_accent(state.accent, state.light);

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
    // 7dp 精致小圆角矩形（利落不椭圆）
    let r_card = dpf(7.5, dpi);
    let r_btn = dpf(6.0, dpi);
    let icon_sz = dpf(16.0, dpi);
    let logo_sz = dpf(18.5, dpi);

    // 纯净克制配色：无紫底/选色块，纯黑锐利线条与文字
    let surface_bg = if state.light {
        argb(255, 255, 255, 255)
    } else {
        theme.surface
    };
    let icon_ink = if state.light {
        argb(255, 31, 34, 46)
    } else {
        argb(255, 232, 234, 244)
    };
    let mode_text_col = if state.light {
        rgb(31, 34, 46)
    } else {
        rgb(236, 238, 246)
    };
    let neutral_hover = if state.light {
        argb(255, 241, 242, 247)
    } else {
        argb(255, 48, 49, 64)
    };
    let neutral_press = if state.light {
        argb(255, 232, 234, 242)
    } else {
        argb(255, 58, 59, 76)
    };
    let rec_red = argb(255, 224, 58, 72);

    let mut mode_draw: Option<(&'static str, D2D_RECT_F, COLORREF)> = None;

    with_pargb_graphics(dib_bits as *mut u8, win_w, win_h, |gp| {
        // 1. 极致贴身微接触投影（6 步平滑微衰减，总外扩仅 2dp，彻底消除大灰圈与台阶感）
        let shadow_rgb = if state.light { (18u8, 20u8, 38u8) } else { (0u8, 0u8, 0u8) };
        let layers: [(f32, f32, u8); 6] = if state.light {
            [
                (2.2, 1.8, 2),
                (1.7, 1.4, 3),
                (1.3, 1.1, 4),
                (0.9, 0.8, 5),
                (0.5, 0.5, 6),
                (0.2, 0.3, 7),
            ]
        } else {
            [
                (2.6, 2.0, 7),
                (2.0, 1.6, 9),
                (1.5, 1.2, 12),
                (1.0, 0.9, 15),
                (0.6, 0.6, 18),
                (0.2, 0.3, 20),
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

        // 2. 纯白 / 深烟紫卡片底面 + 1px 柔和外边
        fill_round_rect(gp, ox, oy, cw, ch, r_card, surface_bg);
        let outer_ring = if state.light {
            argb(28, 22, 24, 42)
        } else {
            argb(32, 255, 255, 255)
        };
        let mut rpen: *mut GpPen = null_mut();
        GdipCreatePen1(outer_ring, 1.0, UnitPixel, &mut rpen);
        stroke_round_rect(gp, rpen, ox + 0.5, oy + 0.5, cw - 1.0, ch - 1.0, r_card);
        GdipDeletePen(rpen);

        // 3. 静态清晰渲染全部 6 槽（无跟随滑块、无点击波纹、无选色底块）
        for (idx, slot) in slots.iter().enumerate() {
            let rx = ox + slot.rect.left as f32;
            let ry = oy + slot.rect.top as f32;
            let rw = (slot.rect.right - slot.rect.left) as f32;
            let rh = (slot.rect.bottom - slot.rect.top) as f32;
            let cx = rx + rw * 0.5;
            let cy = ry + rh * 0.5;
            let is_hover = hover_idx == Some(idx);
            let is_press = press_idx == Some(idx);

            if is_press {
                fill_round_rect(gp, rx, ry, rw, rh, r_btn, neutral_press);
            } else if is_hover {
                fill_round_rect(gp, rx, ry, rw, rh, r_btn, neutral_hover);
            }

            match slot.action {
                ToolbarAction::OpenMenu => {
                    draw_tongjia_logo_bare(gp, cx, cy, logo_sz, theme.brand_strong);
                }
                ToolbarAction::Voice => {
                    let icol = if state.voice_recording { rec_red } else { icon_ink };
                    draw_tool_icon(gp, ToolbarAction::Voice, cx, cy, icon_sz, icol);
                }
                ToolbarAction::InputPanel | ToolbarAction::Clipboard | ToolbarAction::Settings => {
                    draw_tool_icon(gp, slot.action, cx, cy, icon_sz, icon_ink);
                }
                ToolbarAction::ToggleChinese => {
                    let text = if state.chinese { "中" } else { "英" };
                    mode_draw = Some((
                        text,
                        D2D_RECT_F {
                            left: rx,
                            top: ry,
                            right: rx + rw,
                            bottom: ry + rh,
                        },
                        mode_text_col,
                    ));
                }
            }
        }
    });

    GdiFlush();
    if let Some((text, rc, col)) = mode_draw {
        let _ = TOOLBAR_D2D.with(|cell| {
            let mut slot = cell.borrow_mut();
            if slot.is_none() {
                *slot = ToolbarD2dRenderer::create(dpi);
            }
            slot.as_mut()
                .is_some_and(|r| r.draw_mode_text(mem_dc, win_w, win_h, dpi, text, rc, col))
        });
        GdiFlush();
    }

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

fn hit_test_slot(client_x: i32, client_y: i32) -> Option<usize> {
    let g = rt().lock().unwrap();
    hit_test_slot_locked(&g, client_x, client_y)
}

fn hit_test_slot_locked(g: &ToolbarRuntime, client_x: i32, client_y: i32) -> Option<usize> {
    let lx = client_x - g.pad_x;
    let ly = client_y - g.pad_top;
    for (idx, slot) in g.slots.iter().enumerate() {
        if lx >= slot.rect.left
            && lx <= slot.rect.right
            && ly >= slot.rect.top
            && ly <= slot.rect.bottom
        {
            return Some(idx);
        }
    }
    None
}

unsafe extern "system" fn toolbar_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        WM_APP_SYNC_TOOLBAR => {
            apply_pending_state(hwnd);
            0
        }
        WM_SETCURSOR => {
            let (dragging, has_hover) = {
                let g = rt().lock().unwrap();
                (g.dragging, g.hover_idx.is_some())
            };
            let cur = if dragging {
                IDC_SIZEALL
            } else if has_hover {
                IDC_HAND
            } else {
                IDC_ARROW
            };
            SetCursor(LoadCursorW(null_mut(), cur));
            1
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;

            let (is_pressed, start_pt, start_cx, start_cy, was_dragging) = {
                let g = rt().lock().unwrap();
                (
                    g.lbtn_down || g.dragging,
                    g.drag_start_pt,
                    g.drag_start_card_x,
                    g.drag_start_card_y,
                    g.dragging,
                )
            };

            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut tme);

            if is_pressed {
                let mut pt: POINT = std::mem::zeroed();
                GetCursorPos(&mut pt);
                let dx = pt.x - start_pt.x;
                let dy = pt.y - start_pt.y;
                if was_dragging || dx.abs() >= 4 || dy.abs() >= 4 {
                    let (work, dpi) = monitor_work_and_dpi(Some(pt), hwnd);
                    let (card_w, card_h, slots) = compute_layout(dpi);
                    let (nx, ny) =
                        clamp_to_work(start_cx + dx, start_cy + dy, card_w, card_h, work, dpi);
                    let pad_x = dpf(SHADOW_PAD_X_DP, dpi).ceil() as i32;
                    let pad_top = dpf(SHADOW_PAD_TOP_DP, dpi).ceil() as i32;
                    let pad_bottom = dpf(SHADOW_PAD_BOTTOM_DP, dpi).ceil() as i32;
                    let dpi_changed = {
                        let mut g = rt().lock().unwrap();
                        let chg = g.dpi != dpi;
                        g.dragging = true;
                        g.hover_idx = None;
                        g.dpi = dpi;
                        g.card_w = card_w;
                        g.card_h = card_h;
                        g.pad_x = pad_x;
                        g.pad_top = pad_top;
                        g.pad_bottom = pad_bottom;
                        g.card_screen_x = nx;
                        g.card_screen_y = ny;
                        g.slots = slots;
                        chg
                    };
                    if dpi_changed || !was_dragging {
                        render_layered_toolbar(hwnd);
                    } else {
                        SetWindowPos(
                            hwnd,
                            null_mut(),
                            nx - pad_x,
                            ny - pad_top,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                    return 0;
                }
            }

            let hit = hit_test_slot(x, y);
            let changed = {
                let mut g = rt().lock().unwrap();
                let c = g.hover_idx != hit;
                g.hover_idx = hit;
                c
            };
            if changed {
                render_layered_toolbar(hwnd);
            }
            0
        }
        WM_MOUSELEAVE => {
            let changed = {
                let mut g = rt().lock().unwrap();
                let c = g.hover_idx.is_some();
                g.hover_idx = None;
                c
            };
            if changed {
                render_layered_toolbar(hwnd);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut pt: POINT = std::mem::zeroed();
            GetCursorPos(&mut pt);
            let hit = hit_test_slot(x, y);
            {
                let mut g = rt().lock().unwrap();
                g.press_idx = hit;
                g.lbtn_down = true;
                g.dragging = false;
                g.drag_start_pt = pt;
                g.drag_start_card_x = g.card_screen_x;
                g.drag_start_card_y = g.card_screen_y;
            }
            SetCapture(hwnd);
            render_layered_toolbar(hwnd);
            0
        }
        WM_LBUTTONUP => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;

            let (was_dragging, action_opt, saved_pos, on_action, on_pos_saved) = {
                let mut g = rt().lock().unwrap();
                let wd = g.dragging;
                let pidx = g.press_idx.take();
                g.lbtn_down = false;
                g.dragging = false;
                let chosen = if !wd {
                    let up_hit = hit_test_slot_locked(&g, x, y);
                    match (pidx, up_hit) {
                        (Some(a), Some(b)) if a == b => Some(a),
                        (None, Some(b)) => Some(b),
                        _ => None,
                    }
                } else {
                    None
                };
                let act = chosen.and_then(|i| g.slots.get(i)).map(|s| s.action);
                (
                    wd,
                    act,
                    (g.card_screen_x, g.card_screen_y),
                    g.on_action.clone(),
                    g.on_pos_saved.clone(),
                )
            };

            let _ = ReleaseCapture();
            render_layered_toolbar(hwnd);

            if was_dragging {
                if let Some(cb) = on_pos_saved {
                    cb(saved_pos.0, saved_pos.1);
                }
            } else if let (Some(action), Some(cb)) = (action_opt, on_action) {
                let mut pt: POINT = std::mem::zeroed();
                GetCursorPos(&mut pt);
                cb(action, pt.x, pt.y);
            }
            0
        }
        WM_CAPTURECHANGED => {
            let need_repaint = {
                let mut g = rt().lock().unwrap();
                if g.dragging || g.press_idx.is_some() || g.lbtn_down {
                    g.dragging = false;
                    g.press_idx = None;
                    g.lbtn_down = false;
                    true
                } else {
                    false
                }
            };
            if need_repaint {
                render_layered_toolbar(hwnd);
            }
            0
        }
        WM_RBUTTONDOWN => 0,
        WM_RBUTTONUP => {
            let cb = { rt().lock().unwrap().on_action.clone() };
            if let Some(f) = cb {
                let mut pt: POINT = std::mem::zeroed();
                GetCursorPos(&mut pt);
                f(ToolbarAction::OpenMenu, pt.x, pt.y);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyWindow, UnregisterClassW};

    #[test]
    fn toolbar_layout_order_and_click_survives_release_capture() {
        let (_, _, slots) = compute_layout(96);
        let actions: Vec<ToolbarAction> = slots.iter().map(|s| s.action).collect();
        assert_eq!(
            actions,
            vec![
                ToolbarAction::OpenMenu,
                ToolbarAction::Voice,
                ToolbarAction::InputPanel,
                ToolbarAction::Clipboard,
                ToolbarAction::Settings,
                ToolbarAction::ToggleChinese,
            ]
        );

        let fired: Arc<StdMutex<Vec<ToolbarAction>>> = Arc::new(StdMutex::new(Vec::new()));
        let fired_cb = Arc::clone(&fired);
        unsafe {
            let hinst = GetModuleHandleW(null());
            let cls = to_wide("TongjiaToolbarClickTestV3");
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(toolbar_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: null_mut(),
                hCursor: null_mut(),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: cls.as_ptr(),
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                cls.as_ptr(),
                to_wide("tb_test").as_ptr(),
                WS_POPUP,
                0,
                0,
                224,
                58,
                null_mut(),
                null_mut(),
                hinst,
                null_mut(),
            );
            assert!(!hwnd.is_null());

            let prev_slots;
            let prev_cb;
            let prev_pad_x;
            let prev_pad_top;
            {
                let mut g = rt().lock().unwrap();
                prev_slots = std::mem::replace(&mut g.slots, slots.clone());
                prev_pad_x = std::mem::replace(&mut g.pad_x, 12);
                prev_pad_top = std::mem::replace(&mut g.pad_top, 8);
                prev_cb = g.on_action.replace(Arc::new(move |act, _, _| {
                    fired_cb.lock().unwrap().push(act);
                }));
            }

            for slot in &slots {
                let cx = (slot.rect.left + slot.rect.right) / 2 + 12;
                let cy = (slot.rect.top + slot.rect.bottom) / 2 + 8;
                let lp = ((cy as u32 & 0xFFFF) << 16 | (cx as u32 & 0xFFFF)) as isize;
                toolbar_wnd_proc(hwnd, WM_LBUTTONDOWN, 0, lp);
                toolbar_wnd_proc(hwnd, WM_LBUTTONUP, 0, lp);
            }

            {
                let mut g = rt().lock().unwrap();
                g.slots = prev_slots;
                g.pad_x = prev_pad_x;
                g.pad_top = prev_pad_top;
                g.on_action = prev_cb;
            }
            DestroyWindow(hwnd);
            UnregisterClassW(cls.as_ptr(), hinst);
        }

        assert_eq!(*fired.lock().unwrap(), actions);
    }
}
