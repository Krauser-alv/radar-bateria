use crate::{domain::Level, geometry::Rect, native::wide, Layer, Row, Widget};
use std::{
    collections::BTreeMap,
    io,
    mem::size_of,
    ptr::{null, null_mut},
};
use tauri::AppHandle;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        WindowsAndMessaging::*,
    },
};

const CLASS: &str = "Volt.BatteryIndicator";

#[derive(Default)]
pub struct Hud {
    windows: BTreeMap<String, Surface>,
    registered: bool,
}

impl Hud {
    pub fn sync(&mut self, app: &AppHandle, layers: &BTreeMap<String, Layer>) -> io::Result<()> {
        let wants: BTreeMap<_, _> = layers
            .values()
            .flat_map(|layer| {
                layer
                    .widgets
                    .iter()
                    .map(move |widget| (widget.key.as_str(), (layer, widget)))
            })
            .collect();
        self.windows
            .retain(|key, _| wants.contains_key(key.as_str()));
        if wants.is_empty() {
            return Ok(());
        }
        if !self.registered {
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: unsafe { GetModuleHandleW(null()) },
                lpszClassName: null(),
                ..Default::default()
            };
            let name = wide(CLASS);
            let class = WNDCLASSW {
                lpszClassName: name.as_ptr(),
                ..class
            };
            if unsafe { RegisterClassW(&class) } == 0 {
                return Err(io::Error::last_os_error());
            }
            self.registered = true;
        }
        for (key, (layer, widget)) in wants {
            if !self.windows.contains_key(key) {
                self.windows
                    .insert(key.to_owned(), Surface::new(app.clone(), key)?);
            }
            self.windows.get_mut(key).unwrap().update(layer, widget)?;
        }
        Ok(())
    }

    pub fn clear(&mut self) {
        self.windows.clear();
    }
}

struct Input {
    app: AppHandle,
    key: String,
    editing: bool,
}

unsafe extern "system" fn window_proc(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let input = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Input;
    if !input.is_null() {
        match msg {
            WM_NCDESTROY => {
                SetWindowLongPtrW(window, GWLP_USERDATA, 0);
                drop(Box::from_raw(input));
            }
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_NCHITTEST if !(*input).editing => return HTTRANSPARENT as LRESULT,
            WM_SETCURSOR if (*input).editing => {
                SetCursor(LoadCursorW(null_mut(), IDC_SIZEALL));
                return 1;
            }
            WM_LBUTTONDOWN if (*input).editing => {
                let mut pos = POINT {
                    x: (l as i16).into(),
                    y: ((l >> 16) as i16).into(),
                };
                if ClientToScreen(window, &mut pos) != 0 {
                    crate::start_drag(&(*input).app, &(*input).key, pos.x, pos.y);
                }
                return 0;
            }
            _ => {}
        }
    }
    DefWindowProcW(window, msg, w, l)
}

struct Surface {
    handle: isize,
    shown: Option<(Rect, Paint)>,
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.handle as HWND) };
    }
}

impl Surface {
    fn new(app: AppHandle, key: &str) -> io::Result<Self> {
        let window = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST,
                wide(CLASS).as_ptr(),
                wide(&format!("{} · Indicador", crate::APP_NAME)).as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        let input = Box::new(Input {
            app,
            key: key.to_owned(),
            editing: false,
        });
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(input) as isize) };
        Ok(Self {
            handle: window as isize,
            shown: None,
        })
    }

    fn update(&mut self, layer: &Layer, widget: &Widget) -> io::Result<()> {
        let rect = widget.geometry;
        let paint = Paint::new(layer, widget);
        let window = self.handle as HWND;
        let same_content = self
            .shown
            .as_ref()
            .is_some_and(|(old, p)| old.w == rect.w && old.h == rect.h && *p == paint);
        if same_content && self.shown.as_ref().is_some_and(|(old, _)| *old == rect) {
            return Ok(());
        }
        unsafe {
            if same_content {
                if SetWindowPos(
                    window,
                    null_mut(),
                    rect.x,
                    rect.y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                ) == 0
                {
                    return Err(io::Error::last_os_error());
                }
            } else {
                let mut canvas = Canvas::new(rect.w as i32, rect.h as i32)?;
                paint_surface(&mut canvas, &paint)?;
                let size = SIZE {
                    cx: rect.w as i32,
                    cy: rect.h as i32,
                };
                let pos = POINT {
                    x: rect.x,
                    y: rect.y,
                };
                let src = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                if UpdateLayeredWindow(
                    window,
                    null_mut(),
                    &pos,
                    &size,
                    canvas.dc,
                    &src,
                    0,
                    &blend,
                    ULW_ALPHA,
                ) == 0
                {
                    return Err(io::Error::last_os_error());
                }
                let user = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Input;
                (*user).editing = paint.editing;
                let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
                let style = if paint.editing {
                    style & !WS_EX_TRANSPARENT
                } else {
                    style | WS_EX_TRANSPARENT
                };
                SetWindowLongPtrW(window, GWL_EXSTYLE, style as isize);
                if self
                    .shown
                    .as_ref()
                    .is_none_or(|(_, old)| old.rows != paint.rows)
                {
                    let title = paint
                        .rows
                        .iter()
                        .map(|row| {
                            format!(
                                "{}: {}{}{}",
                                row.name,
                                level_text(&row.level),
                                if row.charging { " (cargando)" } else { "" },
                                match row.mic_muted {
                                    Some(true) => crate::i18n::text(
                                        " · Micrófono silenciado",
                                        " · Microphone muted"
                                    ),
                                    Some(false) => crate::i18n::text(
                                        " · Micrófono sin silenciar",
                                        " · Microphone unmuted"
                                    ),
                                    None => "",
                                }
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    SetWindowTextW(
                        window,
                        wide(&format!("{} · Indicador · {title}", crate::APP_NAME)).as_ptr(),
                    );
                }
                if self.shown.is_none() {
                    ShowWindow(window, SW_SHOWNOACTIVATE);
                }
            }
        }
        self.shown = Some((rect, paint));
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Palette {
    background: u32,
    text: u32,
    accent: u32,
    good: u32,
    low: u32,
    critical: u32,
}

fn palette() -> Palette {
    let mut high = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let high_contrast = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            high.cbSize,
            (&mut high as *mut HIGHCONTRASTW).cast(),
            0,
        )
    } != 0
        && high.dwFlags & HCF_HIGHCONTRASTON != 0;
    if high_contrast {
        let background = colorref(unsafe { GetSysColor(COLOR_WINDOW) });
        let text = colorref(unsafe { GetSysColor(COLOR_WINDOWTEXT) });
        return Palette {
            background,
            text,
            accent: text,
            good: text,
            low: text,
            critical: text,
        };
    }
    Palette {
        background: 0x101721,
        text: 0xffffff,
        accent: 0x76caff,
        good: 0x89efcc,
        low: 0xffd687,
        critical: 0xff9b91,
    }
}
fn colorref(rgb: u32) -> u32 {
    (rgb & 0xff) << 16 | rgb & 0xff00 | (rgb >> 16) & 0xff
}

#[derive(Clone, PartialEq)]
struct Paint {
    rows: Vec<Row>,
    extra: usize,
    cols: usize,
    opacity: u8,
    smart: bool,
    glass: bool,
    palette: Palette,
    zoom: f64,
    editing: bool,
    style: u8,
}

impl Paint {
    fn new(layer: &Layer, widget: &Widget) -> Self {
        Self {
            rows: widget.rows.clone(),
            extra: widget.extra,
            cols: widget.layout.cols,
            opacity: widget.opacity,
            smart: widget.smart,
            glass: widget.glass,
            palette: palette(),
            zoom: layer.scale * f64::from(layer.size) / 100.0,
            editing: layer.editing,
            style: layer.style,
        }
    }

    fn px(&self, logical: f64) -> i32 {
        (logical * self.zoom).round().max(1.0) as i32
    }
}

struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u32,
    width: i32,
    height: i32,
}

impl Canvas {
    fn new(width: i32, height: i32) -> io::Result<Self> {
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        if dc.is_null() {
            return Err(io::Error::last_os_error());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        let bitmap =
            unsafe { CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
        if bitmap.is_null() {
            let error = io::Error::last_os_error();
            unsafe { DeleteDC(dc) };
            return Err(error);
        }
        let previous = unsafe { SelectObject(dc, bitmap) };
        let mut canvas = Self {
            dc,
            bitmap,
            previous,
            pixels: bits.cast(),
            width,
            height,
        };
        canvas.pixels().fill(0);
        unsafe {
            SetBkMode(dc, TRANSPARENT as i32);
        }
        Ok(canvas)
    }

    fn pixels(&mut self) -> &mut [u32] {
        // GDI batches CPU-side DIB operations until flushed.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.pixels, self.width as usize * self.height as usize)
        }
    }

    fn fill(&mut self, shape: Shape, border: i32) {
        let stride = self.width as usize;
        let pixels = self.pixels();
        for y in shape.bounds.top..shape.bounds.bottom {
            for x in shape.bounds.left..shape.bounds.right {
                if shape.contains(x, y) {
                    let inner = Shape {
                        bounds: inset(shape.bounds, border),
                        radius: (shape.radius - border).max(0),
                        ..shape
                    };
                    pixels[y as usize * stride + x as usize] = if inner.contains(x, y) {
                        shape.background
                    } else {
                        shape.edge
                    };
                }
            }
        }
    }

    fn finish(&mut self, shapes: &[(Shape, bool)], base_alpha: u32, glass: bool) {
        let stride = self.width as usize;
        let pixels = self.pixels();
        for &(shape, boosted) in shapes {
            let alpha = if boosted { 255 } else { base_alpha };
            for y in shape.bounds.top..shape.bounds.bottom {
                for x in shape.bounds.left..shape.bounds.right {
                    let p = &mut pixels[y as usize * stride + x as usize];
                    *p = if shape.contains(x, y) {
                        let pixel_alpha =
                            if glass && !boosted && (*p & 0xffffff) == shape.background {
                                (alpha * 86 + 50) / 100
                            } else {
                                alpha
                            };
                        premultiply(*p, pixel_alpha)
                    } else {
                        0
                    };
                }
            }
        }
    }

    fn charge_ring(&mut self, left: i32, top: i32, size: i32, score: u8, color: u32) {
        if size < 4 {
            return;
        }
        let radius = f64::from(size) / 2.0;
        let inner = (radius - (radius / 8.0).max(1.0)).powi(2);
        let outer = radius.powi(2);
        let stride = self.width as usize;
        let width = self.width;
        let height = self.height;
        let angle = f64::from(score.min(100)) * std::f64::consts::TAU / 100.0;
        let pixels = self.pixels();
        for y in top.max(0)..(top + size).min(height) {
            for x in left.max(0)..(left + size).min(width) {
                let dx = f64::from(x - left) + 0.5 - radius;
                let dy = f64::from(y - top) + 0.5 - radius;
                let distance = dx * dx + dy * dy;
                if distance >= inner && distance <= outer {
                    let position = dx.atan2(-dy).rem_euclid(std::f64::consts::TAU);
                    pixels[y as usize * stride + x as usize] =
                        if position < angle { color } else { 0x303b49 };
                }
            }
        }
    }

    fn meter(&mut self, bounds: RECT, score: u8, color: u32, background: u32) {
        let width = bounds.right - bounds.left;
        if width <= 0 || bounds.bottom <= bounds.top {
            return;
        }
        let filled = bounds.left + width * i32::from(score.min(100)) / 100;
        let stride = self.width as usize;
        let width = self.width;
        let height = self.height;
        let pixels = self.pixels();
        for y in bounds.top.max(0)..bounds.bottom.min(height) {
            for x in bounds.left.max(0)..bounds.right.min(width) {
                pixels[y as usize * stride + x as usize] =
                    if x < filled { color } else { background };
            }
        }
    }

    fn text(&self, font: &Font, value: &str, mut bounds: RECT, color: u32, flags: u32) {
        if bounds.right <= bounds.left || bounds.bottom <= bounds.top {
            return;
        }
        let value: Vec<_> = value.encode_utf16().collect();
        unsafe {
            let old = SelectObject(self.dc, font.0);
            SetTextColor(self.dc, colorref(color));
            DrawTextW(
                self.dc,
                value.as_ptr(),
                value.len() as i32,
                &mut bounds,
                flags | DT_NOPREFIX | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            SelectObject(self.dc, old);
        }
    }

    fn text_width(&self, font: &Font, value: &str) -> i32 {
        let value: Vec<_> = value.encode_utf16().collect();
        let mut size = SIZE::default();
        unsafe {
            let old = SelectObject(self.dc, font.0);
            GetTextExtentPoint32W(self.dc, value.as_ptr(), value.len() as i32, &mut size);
            SelectObject(self.dc, old);
        }
        size.cx
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

struct Font(HFONT);
impl Font {
    fn new(face: &str, pixels: i32, weight: u32) -> io::Result<Self> {
        let font = unsafe {
            CreateFontW(
                -pixels,
                0,
                0,
                0,
                weight as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                ANTIALIASED_QUALITY as u32,
                0,
                wide(face).as_ptr(),
            )
        };
        if font.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(font))
        }
    }
}
impl Drop for Font {
    fn drop(&mut self) {
        unsafe { DeleteObject(self.0) };
    }
}

#[derive(Clone, Copy)]
struct Shape {
    bounds: RECT,
    radius: i32,
    background: u32,
    edge: u32,
}
impl Shape {
    fn contains(self, x: i32, y: i32) -> bool {
        let b = self.bounds;
        if x < b.left || x >= b.right || y < b.top || y >= b.bottom {
            return false;
        }
        let r = self
            .radius
            .min((b.right - b.left) / 2)
            .min((b.bottom - b.top) / 2);
        if r <= 1 {
            return true;
        }
        let dx = (b.left + r - 1 - x).max(x - (b.right - r)).max(0);
        let dy = (b.top + r - 1 - y).max(y - (b.bottom - r)).max(0);
        dx * dx + dy * dy <= (r - 1) * (r - 1)
    }
}

fn inset(b: RECT, gap: i32) -> RECT {
    RECT {
        left: b.left + gap,
        top: b.top + gap,
        right: b.right - gap,
        bottom: b.bottom - gap,
    }
}
fn mix(a: u32, b: u32, amount: u32) -> u32 {
    [0, 8, 16]
        .into_iter()
        .map(|shift| {
            ((((a >> shift) & 255) * (255 - amount) + ((b >> shift) & 255) * amount + 127) / 255)
                << shift
        })
        .sum()
}
fn premultiply(rgb: u32, alpha: u32) -> u32 {
    (alpha << 24) | mix(0, rgb, alpha)
}

fn level_text(level: &Level) -> String {
    match level {
        Level::Tier(n) => crate::hud_runtime::tier_label(*n).into(),
        Level::Percent(n) => format!("{n} %"),
        Level::Wired => crate::i18n::tr("ui.por_cable").into(),
        Level::Unknown => crate::i18n::tr("ui.sin_lectura").into(),
    }
}

fn render(canvas: &mut Canvas, paint: &Paint) -> io::Result<()> {
    let colors = paint.palette;
    let charge = crate::hud_runtime::charge_style(paint.style);

    let name = Font::new("Segoe UI", paint.px(16.0), FW_SEMIBOLD)?;
    let strong = Font::new("Segoe UI", paint.px(charge.font), FW_BOLD)?;
    let small = Font::new("Segoe UI", paint.px(11.0), FW_SEMIBOLD)?;
    let width = canvas.width;
    let height = canvas.height;
    let mut shapes = Vec::new();
    let cells = paint.rows.len() + usize::from(paint.extra > 0);
    let line_count = cells.max(1).div_ceil(paint.cols) as i32;
    let mut highlights = Vec::new();
    for index in 0..cells {
        let col = (index % paint.cols) as i32;
        let line = (index / paint.cols) as i32;
        let cols = paint.cols as i32;
        let reserve = height;
        let scale = paint.px(1.0);
        let cell = RECT {
            left: width * col / cols,
            right: width * (col + 1) / cols,
            top: reserve * line / line_count,
            bottom: reserve * (line + 1) / line_count,
        };
        let gap = scale
            .min(((cell.right - cell.left).min(cell.bottom - cell.top) - 1) / 2)
            .max(0);
        let b = inset(cell, gap);
        let row = paint.rows.get(index);
        let color = match row {
            Some(r) if r.level.score() <= 20 => colors.critical,
            Some(r) if r.level.score() <= 40 => colors.low,
            _ => colors.good,
        };
        let shape = Shape {
            bounds: b,
            radius: paint.px(11.0),
            background: colors.background,
            edge: if paint.editing {
                colors.accent
            } else if paint.glass {
                0x5c7075
            } else {
                0x303b49
            },
        };
        canvas.fill(
            shape,
            if paint.editing {
                paint.px(2.0)
            } else {
                paint.px(1.0)
            },
        );
        let boosted = row.is_some_and(|r| r.needs_full_opacity(paint.smart));
        shapes.push((shape, boosted));
        let text = inset(b, paint.px(charge.inset));
        let Some(row) = row else {
            canvas.text(
                &strong,
                &format!("+{}", paint.extra),
                text,
                colors.text,
                DT_CENTER,
            );
            continue;
        };
        let icon_size = paint.px(charge.icon).min((b.bottom - b.top - 4).max(0));
        let label = crate::hud_runtime::charge_label(&row.level, row.charging, row.low);
        let gap = paint.px(charge.gap);
        let status = canvas.text_width(&strong, &label);
        let mic_size = paint.px(charge.mic);
        let mic_space = if row.mic_muted.is_some() {
            mic_size + gap
        } else {
            0
        };
        let content = icon_size + gap + status + mic_space;
        let left = if paint.style != 2 {
            text.left
        } else {
            ((text.left + text.right - content) / 2).max(text.left)
        };
        let right = if paint.style != 2 {
            text.right
        } else {
            (left + content).min(text.right)
        };
        let title = if paint.style == 1 && b.bottom - b.top >= paint.px(48.0) {
            RECT {
                bottom: b.top + paint.px(34.0),
                ..text
            }
        } else {
            text
        };
        let icon_top = (title.top + title.bottom - icon_size) / 2;
        canvas.charge_ring(left, icon_top, icon_size, row.level.score(), color);
        let inset_icon = paint.px(5.0).min(icon_size / 4);
        icon(
            canvas,
            &row.icon,
            colors.text,
            left + inset_icon,
            icon_top + inset_icon,
            icon_size - 2 * inset_icon,
        );
        if let Some(muted) = row.mic_muted {
            let kind = if muted { "micOff" } else { "mic" };
            let color = if muted { colors.critical } else { colors.text };
            let x = right - mic_size;
            let y = (title.top + title.bottom - mic_size) / 2;
            if row.mic_highlight && !boosted && paint.opacity < 100 {
                highlights.push((kind, color, x, y, mic_size));
            } else {
                icon(canvas, kind, color, x, y, mic_size);
            }
        }
        let right = right - mic_space;
        canvas.text(
            &strong,
            &label,
            RECT {
                left: (right - status).max(left + icon_size),
                right,
                ..title
            },
            color,
            DT_RIGHT,
        );
        if paint.style != 2 {
            canvas.text(
                &name,
                &row.name,
                RECT {
                    left: left + icon_size + gap,
                    right: right - status - gap,
                    ..title
                },
                colors.text,
                DT_LEFT,
            );
        }
        if paint.style == 1 && b.bottom - b.top >= paint.px(48.0) {
            let runtime = crate::hud_runtime::label(row.runtime.as_ref(), row.charging);
            let runtime_width = canvas
                .text_width(&small, &runtime)
                .min((text.right - text.left) / 2);
            let y = b.top + paint.px(42.0);
            canvas.meter(
                RECT {
                    left: left + icon_size + gap,
                    right: text.right - runtime_width - gap,
                    top: y,
                    bottom: y + paint.px(3.0),
                },
                row.level.score(),
                color,
                0x303b49,
            );
            canvas.text(
                &small,
                &runtime,
                RECT {
                    left: text.right - runtime_width,
                    right: text.right,
                    top: b.top + paint.px(34.0),
                    bottom: b.bottom - paint.px(3.0),
                },
                colors.text,
                DT_RIGHT,
            );
        }
    }
    canvas.finish(
        &shapes,
        (u32::from(paint.opacity) * 255 + 50) / 100,
        paint.glass && !paint.editing,
    );
    for (kind, color, x, y, size) in highlights {
        // The canvas is now premultiplied BGRA. Composite just the glyph over it.
        icon(canvas, kind, color | 0xff000000, x, y, size);
    }
    Ok(())
}

fn paint_surface(canvas: &mut Canvas, paint: &Paint) -> io::Result<()> {
    let width = canvas.width as usize;
    let height = canvas.height as usize;
    if width * height > 500_000 {
        return render(canvas, paint);
    }
    let mut large = Canvas::new(canvas.width * 2, canvas.height * 2)?;
    render(
        &mut large,
        &Paint {
            zoom: paint.zoom * 2.0,
            ..paint.clone()
        },
    )?;
    let pixels = large.pixels();
    for (y, row) in canvas.pixels().chunks_exact_mut(width).enumerate() {
        for (x, pixel) in row.iter_mut().enumerate() {
            let i = y * width * 4 + x * 2;
            let colors = [
                pixels[i],
                pixels[i + 1],
                pixels[i + width * 2],
                pixels[i + width * 2 + 1],
            ];
            *pixel = [0, 8, 16, 24]
                .into_iter()
                .map(|shift| {
                    let total: u32 = colors.iter().map(|c| (c >> shift) & 255).sum();
                    ((total + 2) / 4) << shift
                })
                .sum();
        }
    }
    Ok(())
}

// Fluent UI System Icons (MIT, Microsoft). Alpha masks use the same paths as the Vue preview.
use crate::{icon_index, MASKS};

fn icon(canvas: &mut Canvas, kind: &str, color: u32, x: i32, y: i32, size: i32) {
    let index = icon_index(kind);
    if size <= 0 || x < 0 || y < 0 || x + size > canvas.width || y + size > canvas.height {
        return;
    }
    let stride = canvas.width as usize;
    let pixels = canvas.pixels();
    for j in 0..size {
        for i in 0..size {
            let mask = index * 4096 + (j * 64 / size * 64 + i * 64 / size) as usize;
            let dst = &mut pixels[(y + j) as usize * stride + (x + i) as usize];
            let coverage = u32::from(MASKS[mask]);
            let alpha = if color >> 24 == 255 {
                coverage + ((255 - coverage) * (*dst >> 24) + 127) / 255
            } else {
                0
            };
            *dst = (alpha << 24) | mix(*dst, color, coverage);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premultiplies_colors_for_layered_windows() {
        assert_eq!(premultiply(0xff8040, 127), 0x7f7f4020);
        assert_eq!(premultiply(0xffffff, 0), 0);
        assert_eq!(colorref(0x123456), 0x563412);
    }

    #[test]
    fn detailed_label_keeps_room_for_the_xbox_name_and_percentage() {
        let canvas = Canvas::new(564, 80).unwrap();
        let name = Font::new("Segoe UI", 32, FW_SEMIBOLD).unwrap();
        let value = Font::new("Segoe UI", 32, FW_BOLD).unwrap();
        let available = canvas.width - 4 - 40 - 42 - 28;
        assert!(
            canvas.text_width(&name, "Xbox Wireless Controller") + canvas.text_width(&value, "74%")
                <= available
        );
    }

    #[test]
    fn charge_labels_fit_every_style_size_mic_state_and_language() {
        let canvas = Canvas::new(10, 10).unwrap();
        let screen = crate::geometry::Screen {
            id: "s".into(),
            name: "s".into(),
            work: Rect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1080,
            },
            bounds: Rect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1080,
            },
            scale: 1.0,
            primary: true,
        };
        for style in [0u8, 1, 2] {
            let charge = crate::hud_runtime::charge_style(style);
            for size in [80u8, 100, 125, 150] {
                let zoom = f64::from(size) / 100.0;
                let px = |v: f64| (v * zoom).round().max(1.0) as i32;
                let font = Font::new("Segoe UI", px(charge.font), FW_BOLD).unwrap();
                for has_mic in [false, true] {
                    let profile = crate::domain::Profile {
                        style,
                        size,
                        ..Default::default()
                    };
                    let layout = crate::geometry::layout(&screen, &profile, 1, has_mic);
                    let cell = layout.width as i32;
                    let height = layout.height as i32;
                    let gap = px(1.0).min((cell.min(height) - 1) / 2).max(0);
                    let b_height = height - 2 * gap;
                    let text_width = cell - 2 * gap - 2 * px(charge.inset);
                    let icon = px(charge.icon).min((b_height - 4).max(0));
                    let between = px(charge.gap);
                    let mic_space = if has_mic { px(charge.mic) + between } else { 0 };
                    let available = text_width - icon - between - mic_space;
                    assert!(
                        available > 0,
                        "no room for label: style={style} size={size} mic={has_mic}"
                    );
                    for tier in 0..=3u8 {
                        for english in [false, true] {
                            let key = match tier {
                                0 => "ui.critica",
                                1 => "ui.baja",
                                2 => "ui.media",
                                _ => "ui.completa",
                            };
                            let base = crate::i18n::translate(key, english);
                            for prefix in ["", "!", "⚡"] {
                                let label = format!("{prefix}{base}");
                                let needed = canvas.text_width(&font, &label);
                                assert!(
                                    needed <= available,
                                    "label {label:?} needs {needed}px but only {available}px fit \
                                     (style={style} size={size} mic={has_mic} english={english})"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn rounded_cards_leave_transparent_corners() {
        let shape = Shape {
            bounds: RECT {
                left: 2,
                top: 2,
                right: 20,
                bottom: 12,
            },
            radius: 5,
            background: 0,
            edge: 0,
        };
        assert!(!shape.contains(2, 2));
        assert!(shape.contains(10, 2));
        assert!(shape.contains(4, 6));
        assert!(!shape.contains(20, 6));
    }

    #[test]
    fn headset_microphone_is_distinct_in_every_style() {
        let mut paint = Paint {
            rows: vec![Row {
                id: "headset".into(),
                name: "G733 Gaming Headset".into(),
                icon: "headset".into(),
                level: Level::Percent(78),
                charging: false,
                low: false,
                runtime: None,
                mic_muted: None,
                mic_highlight: false,
                demo: false,
            }],
            extra: 0,
            cols: 1,
            opacity: 100,
            smart: false,
            glass: false,
            palette: palette(),
            zoom: 1.0,
            editing: false,
            style: 1,
        };
        for (style, width) in [(0, 266), (1, 308), (2, 138)] {
            paint.style = style;
            let frames = [None, Some(false), Some(true)].map(|state| {
                paint.rows[0].mic_muted = state;
                let mut canvas = Canvas::new(width, 40).unwrap();
                render(&mut canvas, &paint).unwrap();
                canvas.pixels().to_vec()
            });
            assert_ne!(frames[0], frames[1]);
            assert_ne!(frames[0], frames[2]);
            assert_ne!(frames[1], frames[2]);
            paint.opacity = 40;
            for muted in [true, false] {
                paint.rows[0].mic_muted = Some(muted);
                let [normal, highlighted, restored] = [false, true, false].map(|active| {
                    paint.rows[0].mic_highlight = active;
                    let mut canvas = Canvas::new(width, 40).unwrap();
                    render(&mut canvas, &paint).unwrap();
                    canvas.pixels().to_vec()
                });
                assert_eq!(normal, restored);
                assert!(normal.iter().all(|p| p >> 24 <= 102));
                assert!(highlighted.iter().any(|p| p >> 24 == 255));
                for (i, (a, b)) in normal.iter().zip(&highlighted).enumerate() {
                    if a != b {
                        let x = i % width as usize;
                        assert!(x >= width as usize / 2);
                        assert!((10..30).contains(&(i / width as usize)));
                    }
                }
            }
            paint.opacity = 100;
        }
    }

    #[test]
    fn detailed_pills_render_with_transparency() {
        for width in [280, 350] {
            let mut canvas = Canvas::new(width, 80).unwrap();
            let mut paint = Paint {
                rows: vec![
                    Row {
                        id: "pad".into(),
                        name: "Xbox".into(),
                        icon: "controller".into(),
                        level: Level::Tier(0),
                        charging: false,
                        low: true,
                        runtime: None,
                        mic_muted: None,
                        mic_highlight: false,
                        demo: true,
                    },
                    Row {
                        id: "headset".into(),
                        name: "Audífonos".into(),
                        icon: "headset".into(),
                        level: Level::Percent(53),
                        charging: true,
                        low: false,
                        runtime: None,
                        mic_muted: Some(true),
                        mic_highlight: false,
                        demo: true,
                    },
                ],
                extra: 0,
                cols: 1,
                opacity: 50,
                smart: false,
                glass: false,
                palette: Palette {
                    background: 0x271433,
                    text: 0xeeeeee,
                    accent: 0x80a040,
                    good: 0xa0ff90,
                    low: 0xeedd00,
                    critical: 0xfa7a9f,
                },
                zoom: 1.0,
                editing: false,
                style: 1,
            };
            render(&mut canvas, &paint).unwrap();
            let pixels = canvas.pixels();
            assert_eq!(pixels[0], 0);
            assert_eq!(pixels[40 * width as usize], 0);
            assert!(pixels.contains(&premultiply(paint.palette.background, 128)));
            assert!(pixels
                .iter()
                .filter(|p| p.count_ones() > 0)
                .all(|p| p >> 24 == 128));
            for row in pixels.chunks_exact(40 * width as usize) {
                assert!(
                    row.iter()
                        .copied()
                        .filter(|p| *p != 0)
                        .collect::<std::collections::BTreeSet<_>>()
                        .len()
                        > 2
                );
            }
            paint.smart = true;
            for glass in [false, true] {
                paint.glass = glass;
                for (level, charging, expected) in [
                    (Level::Tier(0), false, 255),
                    (Level::Tier(1), false, 128),
                    (Level::Percent(20), false, 255),
                    (Level::Percent(21), false, 128),
                    (Level::Percent(5), true, 128),
                    (Level::Unknown, false, 128),
                ] {
                    paint.rows[0].level = level;
                    paint.rows[0].charging = charging;
                    render(&mut canvas, &paint).unwrap();
                    let alphas: Vec<_> = canvas
                        .pixels()
                        .chunks_exact(40 * width as usize)
                        .map(|row| row.iter().map(|p| p >> 24).max().unwrap())
                        .collect();
                    assert_eq!(alphas, [expected, 128]);
                }
            }
        }
    }
}
