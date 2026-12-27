//! 桐家输入法 · Win11 现代 12dp 精致圆角白瓷悬浮工具栏
//! - 全程 WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW（绝不抢焦点）
//! - 32bpp 预乘 Alpha (PARGB) 多层物理柔影 + 12dp 精致圆角矩形 + 1px 受光内棱 + DirectWrite 锐利绘字
//! - 布局：桐家品牌标(拖动/菜单) ｜ 语音 · 输入板 · 剪贴板 · 设置 ｜ 中/英
//! - 60fps 丝滑微交互：悬停柔底滑移跟随、点击弹性微缩放与品牌色瞬时波纹回弹、录音态呼吸脉冲（静止 0% CPU）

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
    CreateWindowExW, DefWindowProcW, GetCursorPos, KillTimer, LoadCursorW, PostMessageW,
    RegisterClassW, SetCursor, SetTimer, SetWindowPos, ShowWindow, UpdateLayeredWindow, CS_HREDRAW,
    CS_VREDRAW, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDC_SIZEALL, MA_NOACTIVATE, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_APP, WM_CAPTURECHANGED,
    WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER, WNDCLASSW, WS_CLIPSIBLINGS, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E_200B;
const AC_SRC_OVER_U8: u8 = 0;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_APP_SYNC_TOOLBAR: u32 = WM_APP + 31;
const TIMER_ANIM_ID: usize = 331;

/// 柔和多层投影外边距（dp）
const SHADOW_PAD_X_DP: f32 = 14.0;
const SHADOW_PAD_TOP_DP: f32 = 10.0;
const SHADOW_PAD_BOTTOM_DP: f32 = 16.0;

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
    /// 可见卡片尺寸（不含阴影）
    card_w: i32,
    card_h: i32,
    /// 外围透明阴影边距（像素）；默认 0 以便无窗口单测直接按局部坐标命中
    pad_x: i32,
    pad_top: i32,
    pad_bottom: i32,
    /// 可见卡片左上角屏幕坐标（不含阴影）
    card_screen_x: i32,
    card_screen_y: i32,
    slots: Vec<BtnSlot>,
    sep_xs: Vec<f32>,
    hover_idx: Option<usize>,
    press_idx: Option<usize>,
    /// 悬停柔底平滑动效状态（局部坐标 X / 宽 / 透明度）
    hover_pill_x: f32,
    hover_pill_w: f32,
    hover_pill_alpha: f32,
    /// 点击弹性波纹光晕反馈（槽位索引 + 触发时刻）
    pulse_slot: Option<(usize, Instant)>,
    /// 录音呼吸动画基准时刻
    rec_started: Option<Instant>,
    anim_running: bool,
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
            card_w: 220,
            card_h: 38,
            pad_x: 0,
            pad_top: 0,
            pad_bottom: 0,
            card_screen_x: 0,
            card_screen_y: 0,
            slots: Vec::new(),
            sep_xs: Vec::new(),
            hover_idx: None,
            press_idx: None,
            hover_pill_x: 0.0,
            hover_pill_w: 30.0,
            hover_pill_alpha: 0.0,
            pulse_slot: None,
            rec_started: None,
            anim_running: false,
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
                dpf(12.6, dpi).max(9.0),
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
        248,
        64,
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

/// 精致 6 槽布局：桐家官方 Logo ｜ 语音 · 输入板 · 剪贴板 · 设置 ｜ 中/英
fn compute_layout(dpi: u32) -> (i32, i32, Vec<BtnSlot>, Vec<f32>) {
    let pad_x = dp(5, dpi);
    let pad_y = dp(4, dpi);
    let btn_h = dp(30, dpi);
    let btn_w = dp(30, dpi);
    let logo_w = dp(30, dpi);
    let mode_w = dp(32, dpi);
    let gap = dp(2, dpi);
    let sep_w = dp(9, dpi);

    let mut x = pad_x;
    let top = pad_y;
    let bottom = pad_y + btn_h;
    let mut slots = Vec::with_capacity(6);
    let mut sep_xs = Vec::with_capacity(2);

    // 0. 桐家品牌标（左键拖动 / 单击或右键在上下对齐弹出菜单）
    slots.push(BtnSlot {
        action: ToolbarAction::OpenMenu,
        rect: RECT {
            left: x,
            top,
            right: x + logo_w,
            bottom,
        },
    });
    x += logo_w;

    // 分隔线 1
    sep_xs.push(x as f32 + sep_w as f32 * 0.5);
    x += sep_w;

    // 1..4 工具组：语音 · 输入板 · 剪贴板 · 设置
    for (i, action) in [
        ToolbarAction::Voice,
        ToolbarAction::InputPanel,
        ToolbarAction::Clipboard,
        ToolbarAction::Settings,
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
                right: x + btn_w,
                bottom,
            },
        });
        x += btn_w;
    }

    // 分隔线 2
    sep_xs.push(x as f32 + sep_w as f32 * 0.5);
    x += sep_w;

    // 5. 中 / 英状态块
    slots.push(BtnSlot {
        action: ToolbarAction::ToggleChinese,
        rect: RECT {
            left: x,
            top,
            right: x + mode_w,
            bottom,
        },
    });
    x += mode_w;

    let card_w = x + pad_x;
    let card_h = pad_y * 2 + btn_h;
    (card_w, card_h, slots, sep_xs)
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

unsafe fn ensure_anim_timer(hwnd: HWND) {
    let should_start = {
        let mut g = rt().lock().unwrap();
        if !g.anim_running && g.shown {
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

unsafe fn apply_pending_state(hwnd: HWND) {
    let next = {
        let mut g = rt().lock().unwrap();
        g.pending_state.take()
    };
    let Some(next) = next else {
        return;
    };

    if !next.visible {
        KillTimer(hwnd, TIMER_ANIM_ID);
        {
            let mut g = rt().lock().unwrap();
            g.state = next;
            g.shown = false;
            g.hover_idx = None;
            g.press_idx = None;
            g.hover_pill_alpha = 0.0;
            g.pulse_slot = None;
            g.rec_started = None;
            g.anim_running = false;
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
    let (card_w, card_h, slots, sep_xs) = compute_layout(dpi);

    let (pos_x, pos_y) = if need_position {
        let (rx, ry) = next.saved_pos.unwrap_or_else(|| {
            // 默认停靠主屏右下角任务栏上方 18dp，视觉稳重且错开底部居中语音浮岛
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

    let need_rec_anim = {
        let mut g = rt().lock().unwrap();
        let was_rec = g.state.voice_recording;
        if next.voice_recording && !was_rec {
            g.rec_started = Some(Instant::now());
        } else if !next.voice_recording {
            g.rec_started = None;
        }
        g.state = next.clone();
        g.dpi = dpi;
        g.card_w = card_w;
        g.card_h = card_h;
        g.pad_x = pad_x;
        g.pad_top = pad_top;
        g.pad_bottom = pad_bottom;
        g.card_screen_x = pos_x;
        g.card_screen_y = pos_y;
        g.slots = slots;
        g.sep_xs = sep_xs;
        g.positioned = true;
        g.shown = true;
        next.voice_recording
    };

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
    if need_rec_anim {
        ensure_anim_timer(hwnd);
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

/// 严格按官方 `TONGJIA_LOGO_SVG` (viewBox 0 0 128 128) 三次贝塞尔路径绘制桐家品牌微方标（7dp 圆角）
unsafe fn draw_tongjia_logo(
    g: *mut GpGraphics,
    cx: f32,
    cy: f32,
    box_sz: f32,
    accent: u8,
    light: bool,
    theme: &Theme,
) {
    let bx = cx - box_sz * 0.5;
    let by = cy - box_sz * 0.5;
    let r_logo = box_sz * 0.31;
    fill_round_rect(g, bx, by, box_sz, box_sz, r_logo, theme.brand);

    // 顶部微高光棱让品牌标更有温润立体质感
    let mut hpen: *mut GpPen = null_mut();
    GdipCreatePen1(argb(72, 255, 255, 255), 0.9, UnitPixel, &mut hpen);
    stroke_round_rect(g, hpen, bx + 0.5, by + 0.5, box_sz - 1.0, box_sz - 1.0, r_logo);
    GdipDeletePen(hpen);

    let inner = box_sz * 0.78;
    let ox = cx - inner * 0.5;
    let oy = cy - inner * 0.5;
    let s = inner / 128.0;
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

    // 浅粉主题使用深玫红字标，其余主题保持纯白
    let fg = if accent == 1 {
        if light {
            argb(255, 118, 34, 64)
        } else {
            argb(255, 58, 17, 33)
        }
    } else {
        argb(255, 255, 255, 255)
    };
    let mut brush: *mut GpSolidFill = null_mut();
    GdipCreateSolidFill(fg, &mut brush);
    GdipFillPath(g, brush as *mut GpBrush, path);
    GdipDeleteBrush(brush as *mut GpBrush);
    GdipDeletePath(path);
}

/// 绘制工具组 15dp 清晰深墨圆端线框图标（输入板与设置页/菜单 100% 统一为圆角输入面板）
unsafe fn draw_tool_icon(
    g: *mut GpGraphics,
    action: ToolbarAction,
    cx: f32,
    cy: f32,
    s: f32,
    color: u32,
) {
    let mut pen: *mut GpPen = null_mut();
    let stroke = (s * 0.122).clamp(1.45, 2.05);
    GdipCreatePen1(color, stroke, UnitPixel, &mut pen);
    GdipSetPenStartCap(pen, LineCapRound);
    GdipSetPenEndCap(pen, LineCapRound);
    GdipSetPenLineJoin(pen, LineJoinRound);

    match action {
        ToolbarAction::Voice => {
            let mw = s * 0.30;
            let mh = s * 0.48;
            stroke_round_rect(g, pen, cx - mw * 0.5, cy - s * 0.38, mw, mh, mw * 0.5);
            let ar = s * 0.29;
            GdipDrawArc(g, pen, cx - ar, cy - s * 0.24, ar * 2.0, ar * 1.85, 10.0, 160.0);
            GdipDrawLine(g, pen, cx, cy + s * 0.26, cx, cy + s * 0.39);
            GdipDrawLine(g, pen, cx - s * 0.16, cy + s * 0.39, cx + s * 0.16, cy + s * 0.39);
        }
        ToolbarAction::InputPanel => {
            // 统一「输入板」图标：圆角输入面板 + 上方短语横条 + 下方短条与右侧符号微点（替换原四宫格）
            let w = s * 0.80;
            let h = s * 0.72;
            stroke_round_rect(g, pen, cx - w * 0.5, cy - h * 0.5, w, h, s * 0.16);
            GdipDrawLine(g, pen, cx - s * 0.21, cy - s * 0.12, cx + s * 0.21, cy - s * 0.12);
            GdipDrawLine(g, pen, cx - s * 0.21, cy + s * 0.12, cx + s * 0.02, cy + s * 0.12);
            fill_dot(g, cx + s * 0.18, cy + s * 0.12, (s * 0.08).max(1.15), color);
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
            let kr = s * 0.138;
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

unsafe fn tick_animation(hwnd: HWND) {
    let keep_going = {
        let mut g = rt().lock().unwrap();
        if !g.shown {
            g.anim_running = false;
            false
        } else {
            let mut active = false;
            // 1. 悬停柔底平滑动效
            if let Some(hidx) = g.hover_idx {
                if let Some(slot) = g.slots.get(hidx).copied() {
                    let tx = slot.rect.left as f32;
                    let tw = (slot.rect.right - slot.rect.left) as f32;
                    if g.hover_pill_alpha < 0.04 {
                        g.hover_pill_x = tx;
                        g.hover_pill_w = tw;
                    } else {
                        let dx = tx - g.hover_pill_x;
                        let dw = tw - g.hover_pill_w;
                        if dx.abs() > 0.3 {
                            g.hover_pill_x += dx * 0.36;
                            active = true;
                        } else {
                            g.hover_pill_x = tx;
                        }
                        if dw.abs() > 0.3 {
                            g.hover_pill_w += dw * 0.36;
                            active = true;
                        } else {
                            g.hover_pill_w = tw;
                        }
                    }
                    let da = 1.0 - g.hover_pill_alpha;
                    if da.abs() > 0.02 {
                        g.hover_pill_alpha += da * 0.34;
                        active = true;
                    } else {
                        g.hover_pill_alpha = 1.0;
                    }
                }
            } else if g.hover_pill_alpha > 0.02 {
                g.hover_pill_alpha *= 0.68;
                active = true;
            } else {
                g.hover_pill_alpha = 0.0;
            }

            // 2. 点击波纹回弹动效（220ms）
            if let Some((_, t0)) = g.pulse_slot {
                if t0.elapsed().as_secs_f32() < 0.22 {
                    active = true;
                } else {
                    g.pulse_slot = None;
                }
            }

            // 3. 录音呼吸脉冲
            if g.state.voice_recording {
                active = true;
            }

            g.anim_running = active;
            active
        }
    };

    render_layered_toolbar(hwnd);
    if !keep_going {
        KillTimer(hwnd, TIMER_ANIM_ID);
    }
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
        sep_xs,
        hover_idx,
        press_idx,
        hover_pill_x,
        hover_pill_w,
        hover_pill_alpha,
        pulse_info,
        rec_phase,
    ) = {
        let g = rt().lock().unwrap();
        if !g.shown {
            return;
        }
        let pulse = g.pulse_slot.and_then(|(idx, t0)| {
            let p = t0.elapsed().as_secs_f32() / 0.22;
            if p < 1.0 {
                Some((idx, p.clamp(0.0, 1.0)))
            } else {
                None
            }
        });
        let rphase = g
            .rec_started
            .map(|t0| (t0.elapsed().as_secs_f32() * 3.8).sin() * 0.5 + 0.5)
            .unwrap_or(0.0);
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
            g.sep_xs.clone(),
            g.hover_idx,
            g.press_idx,
            g.hover_pill_x,
            g.hover_pill_w,
            g.hover_pill_alpha,
            pulse,
            rphase,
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
    // 12dp 精致圆角矩形（不椭圆，与候选窗和菜单同源）
    let r_card = dpf(12.0, dpi);
    let r_btn = dpf(8.0, dpi);
    let icon_sz_base = dpf(14.8, dpi);
    let logo_sz_base = dpf(22.0, dpi);

    // 清晰深黑图标墨色（响应用户要求：更黑更清楚）
    let icon_ink = if state.light {
        argb(255, 36, 39, 54)
    } else {
        argb(255, 228, 230, 242)
    };
    let soft_active_bg = if state.light {
        blend_argb(theme.surface, theme.brand, 0.14)
    } else {
        blend_argb(theme.surface, theme.brand, 0.25)
    };
    let en_idle_bg = if state.light {
        argb(255, 241, 242, 248)
    } else {
        argb(255, 45, 46, 62)
    };
    let press_bg = if state.light {
        blend_argb(theme.surface, theme.brand, 0.21)
    } else {
        blend_argb(theme.surface, theme.brand, 0.34)
    };
    let brand_text_col = argb_to_colorref(theme.brand_strong);
    let en_text_col = if state.light {
        rgb(36, 39, 54)
    } else {
        rgb(232, 234, 245)
    };

    let mut mode_draw: Option<(&'static str, D2D_RECT_F, COLORREF)> = None;

    with_pargb_graphics(dib_bits as *mut u8, win_w, win_h, |gp| {
        // 1. 多层柔和物理浮影
        let shadow_rgb = if state.light { (18u8, 20u8, 38u8) } else { (0u8, 0u8, 0u8) };
        let layers: [(f32, f32, u8); 4] = if state.light {
            [
                (8.5, 7.5, 10),
                (5.0, 4.5, 14),
                (2.5, 2.2, 16),
                (0.8, 1.0, 18),
            ]
        } else {
            [
                (9.5, 8.0, 26),
                (5.5, 4.8, 34),
                (2.6, 2.4, 42),
                (0.9, 1.0, 46),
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
                r_card + sp * 0.68,
                argb(a, shadow_rgb.0, shadow_rgb.1, shadow_rgb.2),
            );
        }

        // 2. 白瓷 / 深烟紫主底面（全不透明，保证文字锐利）
        fill_round_rect(gp, ox, oy, cw, ch, r_card, theme.surface);

        // 3. 1px 细腻外接触环 + 顶部受光内棱
        let outer_ring = if state.light {
            argb(26, 22, 24, 42)
        } else {
            argb(32, 255, 255, 255)
        };
        let mut rpen: *mut GpPen = null_mut();
        GdipCreatePen1(outer_ring, 1.0, UnitPixel, &mut rpen);
        stroke_round_rect(gp, rpen, ox + 0.5, oy + 0.5, cw - 1.0, ch - 1.0, r_card);
        GdipDeletePen(rpen);

        let top_highlight = if state.light {
            argb(235, 255, 255, 255)
        } else {
            argb(30, 255, 255, 255)
        };
        let mut hpen: *mut GpPen = null_mut();
        GdipCreatePen1(top_highlight, 1.0, UnitPixel, &mut hpen);
        GdipDrawLine(gp, hpen, ox + r_card, oy + 1.2, ox + cw - r_card, oy + 1.2);
        GdipDeletePen(hpen);

        // 4. 分组极细竖向分隔线
        let sep_top = oy + dp(10, dpi) as f32;
        let sep_bot = oy + ch - dp(10, dpi) as f32;
        for &sx in &sep_xs {
            let mut spen: *mut GpPen = null_mut();
            GdipCreatePen1(theme.hairline, 1.0, UnitPixel, &mut spen);
            GdipDrawLine(gp, spen, ox + sx, sep_top, ox + sx, sep_bot);
            GdipDeletePen(spen);
        }

        // 5. 平滑滑移的悬停柔色背板（在各槽位间弹性跟随）
        if hover_pill_alpha > 0.02 && press_idx.is_none() {
            let hcol = with_alpha(theme.hover_bg, (hover_pill_alpha.clamp(0.0, 1.0) * 255.0) as u8);
            let py = oy + dp(4, dpi) as f32;
            let ph = dp(30, dpi) as f32;
            fill_round_rect(gp, ox + hover_pill_x, py, hover_pill_w, ph, r_btn, hcol);
        }

        // 6. 渲染全部按钮槽位（含按压微缩放 + 点击弹性波纹光晕 + 录音呼吸脉冲）
        for (idx, slot) in slots.iter().enumerate() {
            let rx = ox + slot.rect.left as f32;
            let ry = oy + slot.rect.top as f32;
            let rw = (slot.rect.right - slot.rect.left) as f32;
            let rh = (slot.rect.bottom - slot.rect.top) as f32;
            let cx = rx + rw * 0.5;
            let cy = ry + rh * 0.5;
            let is_hover = hover_idx == Some(idx);
            let is_press = press_idx == Some(idx);

            // 点击回弹脉冲进度（0..1）
            let pulse_p = pulse_info.and_then(|(pi, p)| if pi == idx { Some(p) } else { None });
            let scale = if is_press {
                0.90
            } else if let Some(p) = pulse_p {
                // 0 -> 0.45 轻微过冲 1.08，随后回落 1.0
                if p < 0.45 {
                    0.94 + (p / 0.45) * 0.14
                } else {
                    1.08 - ((p - 0.45) / 0.55) * 0.08
                }
            } else {
                1.0
            };

            if is_press {
                fill_round_rect(gp, rx, ry, rw, rh, r_btn, press_bg);
            }

            // 点击瞬时品牌色扩散微环（干净利落的交互确认感）
            if let Some(p) = pulse_p {
                let fade = (1.0 - p).powi(2);
                let fill_a = (fade * if state.light { 54.0 } else { 72.0 }).round() as u8;
                fill_round_rect(gp, rx, ry, rw, rh, r_btn, with_alpha(theme.brand, fill_a));
                let expand = p * dpf(2.8, dpi);
                let ring_a = (fade * 145.0).round() as u8;
                let mut ppen: *mut GpPen = null_mut();
                GdipCreatePen1(with_alpha(theme.brand, ring_a), 1.2, UnitPixel, &mut ppen);
                stroke_round_rect(
                    gp,
                    ppen,
                    rx - expand,
                    ry - expand,
                    rw + expand * 2.0,
                    rh + expand * 2.0,
                    r_btn + expand * 0.6,
                );
                GdipDeletePen(ppen);
            }

            match slot.action {
                ToolbarAction::OpenMenu => {
                    draw_tongjia_logo(
                        gp,
                        cx,
                        cy,
                        logo_sz_base * scale,
                        state.accent,
                        state.light,
                        &theme,
                    );
                }
                ToolbarAction::Voice => {
                    let recording = state.voice_recording;
                    if recording {
                        // 录音态柔和呼吸外晕 + 实心主题圆角底
                        let halo_a = (38.0 + rec_phase * 48.0).round() as u8;
                        let exp = dpf(1.5 + rec_phase * 1.6, dpi);
                        fill_round_rect(
                            gp,
                            rx - exp,
                            ry - exp,
                            rw + exp * 2.0,
                            rh + exp * 2.0,
                            r_btn + exp * 0.5,
                            with_alpha(theme.brand, halo_a),
                        );
                        fill_round_rect(gp, rx, ry, rw, rh, r_btn, theme.brand);
                    }
                    let icol = if recording {
                        if state.accent == 1 {
                            argb(255, 118, 34, 64)
                        } else {
                            argb(255, 255, 255, 255)
                        }
                    } else if is_hover || pulse_p.is_some() {
                        theme.brand_strong
                    } else {
                        icon_ink
                    };
                    draw_tool_icon(gp, ToolbarAction::Voice, cx, cy, icon_sz_base * scale, icol);
                }
                ToolbarAction::InputPanel | ToolbarAction::Clipboard | ToolbarAction::Settings => {
                    let icol = if is_hover || pulse_p.is_some() {
                        theme.brand_strong
                    } else {
                        icon_ink
                    };
                    draw_tool_icon(gp, slot.action, cx, cy, icon_sz_base * scale, icol);
                }
                ToolbarAction::ToggleChinese => {
                    let is_cn = state.chinese;
                    let inset = if is_press { dpf(1.2, dpi) } else { 0.0 };
                    let bg = if is_press {
                        press_bg
                    } else if is_cn {
                        soft_active_bg
                    } else {
                        en_idle_bg
                    };
                    fill_round_rect(
                        gp,
                        rx + inset,
                        ry + inset,
                        rw - inset * 2.0,
                        rh - inset * 2.0,
                        r_btn,
                        bg,
                    );
                    if !is_cn {
                        let mut bpen: *mut GpPen = null_mut();
                        GdipCreatePen1(theme.hairline, 1.0, UnitPixel, &mut bpen);
                        stroke_round_rect(
                            gp,
                            bpen,
                            rx + inset + 0.5,
                            ry + inset + 0.5,
                            (rw - inset * 2.0 - 1.0).max(1.0),
                            (rh - inset * 2.0 - 1.0).max(1.0),
                            r_btn,
                        );
                        GdipDeletePen(bpen);
                    }
                    let text = if is_cn { "中" } else { "英" };
                    let tcol = if is_cn || is_hover {
                        brand_text_col
                    } else {
                        en_text_col
                    };
                    mode_draw = Some((
                        text,
                        D2D_RECT_F {
                            left: rx,
                            top: ry,
                            right: rx + rw,
                            bottom: ry + rh,
                        },
                        tcol,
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
        WM_TIMER => {
            if wparam == TIMER_ANIM_ID {
                tick_animation(hwnd);
            }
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
                    let (card_w, card_h, slots, sep_xs) = compute_layout(dpi);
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
                        g.hover_pill_alpha = 0.0;
                        g.dpi = dpi;
                        g.card_w = card_w;
                        g.card_h = card_h;
                        g.pad_x = pad_x;
                        g.pad_top = pad_top;
                        g.pad_bottom = pad_bottom;
                        g.card_screen_x = nx;
                        g.card_screen_y = ny;
                        g.slots = slots;
                        g.sep_xs = sep_xs;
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
            let (changed, need_anim) = {
                let mut g = rt().lock().unwrap();
                let c = g.hover_idx != hit;
                g.hover_idx = hit;
                if let Some(hidx) = hit {
                    if let Some(slot) = g.slots.get(hidx).copied() {
                        if g.hover_pill_alpha < 0.04 {
                            g.hover_pill_x = slot.rect.left as f32;
                            g.hover_pill_w = (slot.rect.right - slot.rect.left) as f32;
                        }
                    }
                }
                (c, c || g.hover_pill_alpha > 0.02)
            };
            if need_anim {
                ensure_anim_timer(hwnd);
            }
            if changed {
                render_layered_toolbar(hwnd);
            }
            0
        }
        WM_MOUSELEAVE => {
            let (changed, need_anim) = {
                let mut g = rt().lock().unwrap();
                let c = g.hover_idx.is_some();
                g.hover_idx = None;
                (c, c || g.hover_pill_alpha > 0.02)
            };
            if need_anim {
                ensure_anim_timer(hwnd);
            }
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

            // 必须先取出并清空点击/拖拽状态，再调用 ReleaseCapture()！
            // 否则 ReleaseCapture() 同步派发 WM_CAPTURECHANGED 会把 press_idx 与 dragging 清空导致点击失效。
            let (was_dragging, chosen_idx, action_opt, saved_pos, on_action, on_pos_saved) = {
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
                if let Some(ci) = chosen {
                    g.pulse_slot = Some((ci, Instant::now()));
                }
                let act = chosen.and_then(|i| g.slots.get(i)).map(|s| s.action);
                (
                    wd,
                    chosen,
                    act,
                    (g.card_screen_x, g.card_screen_y),
                    g.on_action.clone(),
                    g.on_pos_saved.clone(),
                )
            };

            let _ = ReleaseCapture();
            if chosen_idx.is_some() {
                ensure_anim_timer(hwnd);
            }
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
        let (_, _, slots, _) = compute_layout(96);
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
            let cls = to_wide("TongjiaToolbarClickTestV2");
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
                240,
                40,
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
                prev_pad_x = std::mem::replace(&mut g.pad_x, 14);
                prev_pad_top = std::mem::replace(&mut g.pad_top, 10);
                prev_cb = g.on_action.replace(Arc::new(move |act, _, _| {
                    fired_cb.lock().unwrap().push(act);
                }));
            }

            // 模拟点击每一个按钮（含透明阴影边距偏移）
            for slot in &slots {
                let cx = (slot.rect.left + slot.rect.right) / 2 + 14;
                let cy = (slot.rect.top + slot.rect.bottom) / 2 + 10;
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
