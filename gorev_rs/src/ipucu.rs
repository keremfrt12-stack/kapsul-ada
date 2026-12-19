// Dinamik Ada v1.1
// Fareyle üstüne gelince çıkan ipucu: çubukla aynı koyu cam, kendi küçük katmanlı penceresi.
// Fareyi engellemez (WS_EX_TRANSPARENT), odak almaz.
use windows::core::{w, Result};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Ipucu {
    pub hwnd: HWND,
    rt: ID2D1DCRenderTarget,
    dw: IDWriteFactory,
    fmt: IDWriteTextFormat,
    mem_dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    size: (i32, i32),
    pub text: String,
    pub visible: bool,
}

extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

fn col(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
}

impl Ipucu {
    pub fn new() -> Result<Self> {
        unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None)?.into();
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(proc),
                hInstance: hinst,
                lpszClassName: w!("DinamikAda.Ipucu"),
                ..Default::default()
            };
            RegisterClassExW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                w!("DinamikAda.Ipucu"), w!(""), WS_POPUP, 0, 0, 1, 1, None, None, hinst, None,
            );
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 0.0, dpiY: 0.0, usage: D2D1_RENDER_TARGET_USAGE_NONE, minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = factory.CreateDCRenderTarget(&props)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let fmt = dw.CreateTextFormat(
                w!("Segoe UI Variable Text"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL, 9.0 * 96.0 / 72.0, w!("tr-tr"),
            )?;
            fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let screen = GetDC(None);
            let mem_dc = CreateCompatibleDC(screen);
            ReleaseDC(None, screen);
            Ok(Ipucu { hwnd, rt, dw, fmt, mem_dc, dib: HBITMAP::default(), old: HGDIOBJ::default(),
                       size: (0, 0), text: String::new(), visible: false })
        }
    }

    /// cx: ortası, bottom: alt kenarı (fiziksel piksel).
    pub fn show(&mut self, text: &str, cx: i32, bottom: i32, dpr: f32) {
        if self.visible && self.text == text {
            return;
        }
        if unsafe { self.draw(text, cx, bottom, dpr) }.is_ok() {
            self.text = text.to_string();
            if !self.visible {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
                self.visible = true;
            }
        }
    }

    pub fn hide(&mut self) {
        if self.visible {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.visible = false;
        }
    }

    unsafe fn draw(&mut self, text: &str, cx: i32, bottom: i32, dpr: f32) -> Result<()> {
        let t: Vec<u16> = text.encode_utf16().collect();
        let layout = self.dw.CreateTextLayout(&t, &self.fmt, 600.0, 40.0)?;
        let mut m = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut m)?;
        let (padx, pady) = (10.0f32, 6.0f32);
        let w_dip = (m.widthIncludingTrailingWhitespace + padx * 2.0).ceil();
        let h_dip = (m.height + pady * 2.0).ceil();
        let (pw, ph) = ((w_dip * dpr).ceil() as i32 + 2, (h_dip * dpr).ceil() as i32 + 2);
        if self.size != (pw, ph) {
            if !self.dib.is_invalid() {
                SelectObject(self.mem_dc, self.old);
                let _ = DeleteObject(self.dib);
            }
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = pw;
            bmi.bmiHeader.biHeight = -ph;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB.0;
            let mut bits = std::ptr::null_mut();
            self.dib = CreateDIBSection(self.mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            self.old = SelectObject(self.mem_dc, self.dib);
            self.size = (pw, ph);
        }
        self.rt.BindDC(self.mem_dc, &RECT { left: 0, top: 0, right: pw, bottom: ph })?;
        self.rt.SetDpi(96.0 * dpr, 96.0 * dpr);
        self.rt.BeginDraw();
        self.rt.SetTransform(&Matrix3x2::identity());
        self.rt.Clear(Some(&col(0, 0, 0, 0.0)));
        let r = D2D_RECT_F { left: 0.5, top: 0.5, right: w_dip + 0.5, bottom: h_dip + 0.5 };
        let rr = D2D1_ROUNDED_RECT { rect: r, radiusX: 8.0, radiusY: 8.0 };
        let bg = self.rt.CreateSolidColorBrush(&col(18, 24, 34, 0.94), None)?;
        self.rt.FillRoundedRectangle(&rr, &bg);
        let edge = self.rt.CreateSolidColorBrush(&col(255, 255, 255, 0.16), None)?;
        self.rt.DrawRoundedRectangle(&rr, &edge, 1.0, None);
        let ink = self.rt.CreateSolidColorBrush(&col(255, 255, 255, 0.95), None)?;
        self.rt.DrawTextLayout(D2D_POINT_2F { x: padx + 0.5, y: pady + 0.5 }, &layout, &ink, D2D1_DRAW_TEXT_OPTIONS_NONE);
        self.rt.EndDraw(None, None)?;
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let x = (cx - pw / 2).max(4).min(sw - pw - 4);
        let screen = GetDC(None);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let res = UpdateLayeredWindow(self.hwnd, screen, Some(&POINT { x, y: bottom - ph }), Some(&SIZE { cx: pw, cy: ph }),
                                      self.mem_dc, Some(&POINT { x: 0, y: 0 }), COLORREF(0), Some(&blend), ULW_ALPHA);
        ReleaseDC(None, screen);
        res
    }
}
