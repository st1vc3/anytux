//! Draws with smooth edges, which GDI alone can't, and without flicker.

use super::*;
use std::result::Result::Ok; // GDI+ has one of its own
use windows::Win32::Graphics::GdiPlus::*;

pub const BACK: COLORREF = color(0x1e1e20);
pub const RAISED: COLORREF = color(0x2c2c2e);
pub const RAISED_DOWN: COLORREF = color(0x3a3a3c);
/// Lines between rows, and switches that are off.
pub const LINE: COLORREF = color(0x48484a);
pub const ACCENT: COLORREF = color(0x0077ed);
pub const ACCENT_DOWN: COLORREF = color(0x005fc4);
/// Around what the keyboard is on.
pub const FOCUS: COLORREF = color(0x7cc0ff);
pub const BRIGHT: COLORREF = color(0xf5f5f7);
pub const DIM: COLORREF = color(0xa1a1a6);
pub const WRONG: COLORREF = color(0xff8a80);

/// For titles, buttons, text, small text, and the letter of an OS.
pub type Fonts = [HFONT; 5];
pub const TITLE: usize = 0;
pub const BUTTON: usize = 1;
pub const TEXT: usize = 2;
pub const SMALL: usize = 3;
pub const LETTER: usize = 4;

/// Red, green and blue as Windows wants them.
pub const fn color(rgb: u32) -> COLORREF {
    COLORREF((rgb & 0xff) << 16 | rgb & 0xff00 | rgb >> 16)
}

/// A color that is `share` percent of the way from the first to the second.
pub fn mix(from: COLORREF, to: COLORREF, share: u32) -> COLORREF {
    let part = |at: u32| ((from.0 >> at & 0xff) * (100 - share) + (to.0 >> at & 0xff) * share) / 100;
    COLORREF(part(0) | part(8) << 8 | part(16) << 16)
}

/// The same for GDI+, which has them the other way round.
fn solid(color: COLORREF) -> u32 {
    0xff00_0000 | (color.0 & 0xff) << 16 | color.0 & 0xff00 | color.0 >> 16 & 0xff
}

/// Has to come before all else here.
pub fn start() {
    let input = GdiplusStartupInput {
        GdiplusVersion: 1,
        ..Default::default()
    };
    let mut token = 0;
    // SAFETY: both live across the call. It is never shut down, as the
    // launcher draws until it ends.
    unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) };
}

/// A picture that is shown when this is dropped. Its measures are pixels.
pub struct Canvas {
    to: HDC,
    area: RECT,
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    graphics: *mut GpGraphics,
}

impl Canvas {
    pub fn new(to: HDC, area: RECT, back: COLORREF) -> Canvas {
        // SAFETY: Windows gave the drawing context. What is made here lasts
        // until the drop; GDI+ refuses a null from a call that failed.
        unsafe {
            let dc = CreateCompatibleDC(Some(to));
            let bitmap = CreateCompatibleBitmap(to, area.right - area.left, area.bottom - area.top);
            let before = SelectObject(dc, bitmap.into());
            let brush = CreateSolidBrush(back);
            let all = RECT {
                right: area.right - area.left,
                bottom: area.bottom - area.top,
                ..Default::default()
            };
            FillRect(dc, &all, brush);
            let _ = DeleteObject(brush.into());
            SetBkMode(dc, TRANSPARENT);
            let mut graphics = std::ptr::null_mut();
            GdipCreateFromHDC(dc, &mut graphics);
            GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(graphics, PixelOffsetModeHalf);
            Canvas {
                to,
                area,
                dc,
                bitmap,
                before,
                graphics,
            }
        }
    }

    pub fn width(&self) -> i32 {
        self.area.right - self.area.left
    }
    pub fn height(&self) -> i32 {
        self.area.bottom - self.area.top
    }

    /// Draws only left of this from now on.
    pub fn only_until(&self, x: i32) {
        // SAFETY: our own graphics.
        unsafe { GdipSetClipRectI(self.graphics, 0, 0, x, self.height(), CombineModeReplace) };
    }

    /// A box with round corners; `line` is the width and color of its edge,
    /// which is inside.
    pub fn round(&self, area: [i32; 4], radius: i32, fill: COLORREF, line: Option<(i32, COLORREF)>) {
        self.outline(area, radius, Some(fill), line);
    }

    fn outline(
        &self,
        [x, y, width, height]: [i32; 4],
        radius: i32,
        fill: Option<COLORREF>,
        line: Option<(i32, COLORREF)>,
    ) {
        let inset = line.map_or(0.0, |(line, _)| line as f32 / 2.0);
        let (x, y) = (x as f32 + inset, y as f32 + inset);
        let (width, height) = (width as f32 - 2.0 * inset, height as f32 - 2.0 * inset);
        let d = (2.0 * (radius as f32 - inset)).min(width).min(height);
        // SAFETY: all of this is made, used and deleted here.
        unsafe {
            let mut path = std::ptr::null_mut();
            GdipCreatePath(FillModeAlternate, &mut path);
            GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(path, x + width - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(path, x + width - d, y + height - d, d, d, 0.0, 90.0);
            GdipAddPathArc(path, x, y + height - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(path);
            if let Some(fill) = fill {
                let mut brush = std::ptr::null_mut();
                GdipCreateSolidFill(solid(fill), &mut brush);
                GdipFillPath(self.graphics, brush.cast(), path);
                GdipDeleteBrush(brush.cast());
            }
            if let Some((line, color)) = line {
                let mut pen = std::ptr::null_mut();
                GdipCreatePen1(solid(color), line as f32, UnitPixel, &mut pen);
                GdipDrawPath(self.graphics, pen, path);
                GdipDeletePen(pen);
            }
            GdipDeletePath(path);
        }
    }

    /// Only the edge of such a box.
    pub fn frame(&self, [x, y, width, height]: [i32; 4], radius: i32, (line, color): (i32, COLORREF)) {
        self.outline([x, y, width, height], radius, None, Some((line, color)));
    }

    /// Lines from each point to the next.
    pub fn lines(&self, points: &[(i32, i32)], width: i32, color: COLORREF) {
        // SAFETY: as above.
        unsafe {
            let mut pen = std::ptr::null_mut();
            GdipCreatePen1(solid(color), width as f32, UnitPixel, &mut pen);
            GdipSetPenLineCap197819(pen, LineCapRound, LineCapRound, DashCapFlat);
            for pair in points.windows(2) {
                let ((x1, y1), (x2, y2)) = (pair[0], pair[1]);
                GdipDrawLine(self.graphics, pen, x1 as f32, y1 as f32, x2 as f32, y2 as f32);
            }
            GdipDeletePen(pen);
        }
    }

    pub fn text(
        &self,
        text: &str,
        font: HFONT,
        color: COLORREF,
        [x, y, width, height]: [i32; 4],
        format: DRAW_TEXT_FORMAT,
    ) {
        if text.is_empty() {
            return; // Windows crashes over the end of nothing
        }
        let mut area = RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        let mut text: Vec<u16> = text.encode_utf16().collect();
        let format = format | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX;
        // SAFETY: our own drawing context and the launcher's font.
        unsafe {
            GdipFlush(self.graphics, FlushIntentionSync);
            let before = SelectObject(self.dc, font.into());
            SetTextColor(self.dc, color);
            DrawTextW(self.dc, &mut text, &mut area, format);
            SelectObject(self.dc, before);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        let (x, y) = (self.area.left, self.area.top);
        // SAFETY: what `new` made, which nothing uses after this.
        unsafe {
            GdipDeleteGraphics(self.graphics);
            let _ = BitBlt(self.to, x, y, self.width(), self.height(), Some(self.dc), 0, 0, SRCCOPY);
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// What a button says.
pub fn label(button: HWND) -> String {
    let mut text = [0; 128];
    // SAFETY: a button of ours and a buffer that outlives the call.
    let n = unsafe { GetWindowTextW(button, &mut text) } as usize;
    String::from_utf16_lossy(&text[..n])
}

/// Whether the keyboard is on it and was used, as Windows shows that only then.
pub fn focused(item: &DRAWITEMSTRUCT) -> bool {
    item.itemState.0 & (ODS_FOCUS.0 | ODS_NOFOCUSRECT.0) == ODS_FOCUS.0
}

/// A plain button with its text in the middle.
pub fn push_button(item: &DRAWITEMSTRUCT, fill: COLORREF, tone: COLORREF, font: HFONT, radius: i32, line: i32) {
    let canvas = Canvas::new(item.hDC, item.rcItem, BACK);
    let all = [0, 0, canvas.width(), canvas.height()];
    canvas.round(all, radius, fill, focused(item).then_some((line, FOCUS)));
    canvas.text(&label(item.hwndItem), font, tone, all, DT_CENTER);
}

/// Menus are light otherwise, whatever the window is.
pub fn dark_menus() {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    // SAFETY: Windows has had SetPreferredAppMode there, without a name, since
    // 2019; 2 stands for dark. Where it is missing the menus stay light.
    unsafe {
        if let Ok(theme) = LoadLibraryW(w!("uxtheme.dll"))
            && let Some(set) = GetProcAddress(theme, windows::core::PCSTR(135 as _))
        {
            let set: extern "system" fn(i32) -> i32 = std::mem::transmute(set);
            set(2);
        }
    }
}
