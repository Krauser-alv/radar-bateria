use crate::{
    geometry::{Rect, Screen},
    HudCapabilities, Layer, Row, Widget,
};
use gtk::glib::translate::ToGlibPtr;
use gtk::{cairo, gdk, glib, prelude::*};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use tauri::AppHandle;

use crate::{icon_index, MASKS};
const BACKGROUND: u32 = 0x101721;
const TEXT: u32 = 0xffffff;
const GOOD: u32 = 0x89efcc;
const LOW: u32 = 0xffd687;
const CRITICAL: u32 = 0xff9b91;

type GtkWindow = *mut gtk::ffi::GtkWindow;
type GdkMonitor = *mut gdk::ffi::GdkMonitor;

/// The layer-shell library is optional. Keeping it resident protects the GTK
/// callbacks registered by the library during the lifetime of the process.
struct LayerShell {
    _library: libloading::Library,
    supported: bool,
    init: unsafe extern "C" fn(GtkWindow),
    set_layer: unsafe extern "C" fn(GtkWindow, i32),
    set_monitor: unsafe extern "C" fn(GtkWindow, GdkMonitor),
    set_anchor: unsafe extern "C" fn(GtkWindow, i32, i32),
    set_margin: unsafe extern "C" fn(GtkWindow, i32, i32),
    set_exclusive_zone: unsafe extern "C" fn(GtkWindow, i32),
    set_keyboard_mode: unsafe extern "C" fn(GtkWindow, i32),
}

impl LayerShell {
    fn load() -> Option<Self> {
        // Resolve the documented GTK3 ABI from the system library, then check the
        // advertised Wayland protocol before creating any layer surfaces.
        unsafe {
            let library = libloading::Library::new("libgtk-layer-shell.so.0").ok()?;
            let supported = *library
                .get::<unsafe extern "C" fn() -> i32>(b"gtk_layer_is_supported\0")
                .ok()?;
            let mut shell = Self {
                supported: false,
                init: *library.get(b"gtk_layer_init_for_window\0").ok()?,
                set_layer: *library.get(b"gtk_layer_set_layer\0").ok()?,
                set_monitor: *library.get(b"gtk_layer_set_monitor\0").ok()?,
                set_anchor: *library.get(b"gtk_layer_set_anchor\0").ok()?,
                set_margin: *library.get(b"gtk_layer_set_margin\0").ok()?,
                set_exclusive_zone: *library.get(b"gtk_layer_set_exclusive_zone\0").ok()?,
                set_keyboard_mode: *library.get(b"gtk_layer_set_keyboard_mode\0").ok()?,
                _library: library,
            };
            shell.supported = supported() != 0;
            Some(shell)
        }
    }

    fn initialize(&self, window: &gtk::Window) {
        let window = window.to_glib_none().0;
        // gtk-layer-shell: OVERLAY=3, edges LEFT=0/TOP=2, keyboard NONE=0.
        unsafe {
            (self.init)(window);
            (self.set_layer)(window, 3);
            (self.set_anchor)(window, 0, 1);
            (self.set_anchor)(window, 2, 1);
            (self.set_exclusive_zone)(window, -1);
            (self.set_keyboard_mode)(window, 0);
        }
    }

    fn position(&self, window: &gtk::Window, rect: Rect, monitor_changed: bool) {
        let Some(display) = gdk::Display::default() else {
            return;
        };
        let Some(monitor) = display.monitor_at_point(rect.x, rect.y) else {
            return;
        };
        let bounds = monitor.geometry();
        let window = window.to_glib_none().0;
        unsafe {
            if monitor_changed {
                (self.set_monitor)(window, monitor.to_glib_none().0);
            }
            (self.set_margin)(window, 0, (rect.x - bounds.x()).max(0));
            (self.set_margin)(window, 2, (rect.y - bounds.y()).max(0));
        }
    }
}

thread_local! {
    static LAYER_SHELL: Option<LayerShell> = LayerShell::load();
    static SURFACES: RefCell<BTreeMap<String, Surface>> = RefCell::new(BTreeMap::new());
    static ICONS: Vec<cairo::ImageSurface> = MASKS.chunks_exact(4096).filter_map(|mask|
        cairo::ImageSurface::create_for_data(mask.to_vec(), cairo::Format::A8, 64, 64, 64).ok()
    ).collect();
}

pub fn capabilities() -> HudCapabilities {
    let Some(display) = gdk::Display::default() else {
        return HudCapabilities::default();
    };
    let backend = display.type_().name();
    let x11 = backend.contains("X11");
    let wayland = backend.contains("Wayland");
    let layer_shell =
        wayland && LAYER_SHELL.with(|shell| shell.as_ref().is_some_and(|s| s.supported));
    let floating = x11 || layer_shell;
    let screen = display.default_screen();
    HudCapabilities {
        session: if x11 {
            "x11"
        } else if wayland {
            "wayland"
        } else {
            "unknown"
        },
        floating,
        transparency: screen.rgba_visual().is_some() && screen.is_composited(),
        click_through: layer_shell || (x11 && display.supports_input_shapes()),
        positioning: floating,
        multi_monitor: floating,
        global_shortcut: false,
        fullscreen_detection: false,
        drag: false,
        compact: !floating,
        layer_shell,
    }
}

pub fn watch_display(app: &AppHandle) {
    if let Some(display) = gdk::Display::default() {
        let handle = app.clone();
        display.connect_monitor_added(move |_, _| crate::screen_change(&handle));
        let handle = app.clone();
        display.connect_monitor_removed(move |_, _| crate::screen_change(&handle));
        let screen = display.default_screen();
        let handle = app.clone();
        screen.connect_size_changed(move |_| crate::screen_change(&handle));
        let handle = app.clone();
        screen.connect_composited_changed(move |_| crate::screen_change(&handle));
    }
}

pub fn screens() -> Vec<Screen> {
    let Some(display) = gdk::Display::default() else {
        return Vec::new();
    };
    let primary = display.primary_monitor();
    (0..display.n_monitors())
        .filter_map(|index| display.monitor(index))
        .map(|monitor| {
            let bounds = monitor.geometry();
            let work = monitor.workarea();
            let name = monitor
                .model()
                .map(|n| n.to_string())
                .unwrap_or_else(|| crate::i18n::tr("ui.pantalla").to_owned());
            let rect = |r: gdk::Rectangle| Rect {
                x: r.x(),
                y: r.y(),
                w: r.width().max(1) as u32,
                h: r.height().max(1) as u32,
            };
            Screen {
                id: format!("{}:{}:{}", name, bounds.x(), bounds.y()),
                name,
                bounds: rect(bounds),
                work: rect(work),
                // GDK coordinates are already logical. GTK applies per-output DPI
                // scaling to Cairo automatically.
                scale: 1.0,
                primary: primary.as_ref() == Some(&monitor),
            }
        })
        .collect()
}

#[derive(Clone, PartialEq)]
struct Paint {
    rows: Vec<Row>,
    extra: usize,
    cols: usize,
    size: u8,
    style: u8,
    opacity: u8,
    smart: bool,
    glass: bool,
    transparency: bool,
    compact: bool,
}

struct Surface {
    window: gtk::Window,
    paint: Rc<RefCell<Paint>>,
    bounds: Option<Rect>,
    monitor: String,
    layer_shell: bool,
}

impl Surface {
    fn new(app: &AppHandle, paint: Paint, capabilities: &HudCapabilities) -> Self {
        // X11 window managers can intercept the input on their frame even when
        // the client has an empty input shape. The non-interactive overlay has no frame.
        let unframed =
            !paint.compact && capabilities.session == "x11" && capabilities.click_through;
        let window = gtk::Window::new(if unframed {
            gtk::WindowType::Popup
        } else {
            gtk::WindowType::Toplevel
        });
        window.set_title(crate::i18n::tr("ui.indicador_flotante"));
        window.set_widget_name("radar-native-indicator");
        window.set_resizable(false);
        window.set_decorated(paint.compact);
        window.set_accept_focus(paint.compact);
        window.set_focus_on_map(false);
        window.set_skip_taskbar_hint(!paint.compact);
        window.set_skip_pager_hint(!paint.compact);
        window.set_app_paintable(true);
        window.set_keep_above(!paint.compact);
        if !paint.compact {
            window.set_type_hint(gdk::WindowTypeHint::Utility);
            if capabilities.session == "x11" {
                window.stick();
                if unframed {
                    window.input_shape_combine_region(Some(&cairo::Region::create()));
                }
            }
        }
        let layer_shell = capabilities.layer_shell && !paint.compact;
        if layer_shell {
            LAYER_SHELL.with(|shell| {
                if let Some(shell) = shell {
                    shell.initialize(&window);
                }
            });
        }
        if paint.transparency {
            if let Some(display) = gdk::Display::default() {
                window.set_visual(display.default_screen().rgba_visual().as_ref());
            }
        }
        let paint = Rc::new(RefCell::new(paint));
        let draw = paint.clone();
        window.connect_draw(move |widget, context| {
            render(
                context,
                &draw.borrow(),
                widget.allocated_width(),
                widget.allocated_height(),
            );
            glib::Propagation::Stop
        });
        let handle = app.clone();
        window.connect_delete_event(move |_, _| {
            crate::close_compact_indicator(&handle);
            glib::Propagation::Stop
        });
        Self {
            window,
            paint,
            bounds: None,
            monitor: String::new(),
            layer_shell,
        }
    }

    fn update(&mut self, paint: Paint, bounds: Rect, monitor: &str, click_through: bool) {
        let compact = paint.compact;
        if *self.paint.borrow() != paint {
            *self.paint.borrow_mut() = paint;
            self.window.queue_draw();
        }
        self.window
            .set_title(crate::i18n::tr("ui.indicador_flotante"));
        if self.bounds != Some(bounds) || self.monitor != monitor {
            let width = bounds.w as i32;
            let height = bounds.h as i32;
            self.window.set_size_request(width, height);
            self.window.resize(width, height);
            if !compact {
                if self.layer_shell {
                    let monitor_changed = self.monitor != monitor;
                    LAYER_SHELL.with(|shell| {
                        if let Some(shell) = shell {
                            shell.position(&self.window, bounds, monitor_changed);
                        }
                    });
                } else {
                    self.window.move_(bounds.x, bounds.y);
                }
            }
            self.bounds = Some(bounds);
            self.monitor = monitor.to_owned();
        }
        if !self.window.is_visible() {
            self.window.show_all();
            if let Some(window) = self.window.window() {
                window.set_pass_through(click_through && !compact);
            }
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // All construction, updates and destruction occur on the GTK main thread.
        unsafe {
            self.window.destroy();
        }
    }
}

pub fn sync(
    app: &AppHandle,
    layers: &BTreeMap<String, Layer>,
    capabilities: &HudCapabilities,
    compact: bool,
) {
    SURFACES.with(|surfaces| {
        let mut surfaces = surfaces.borrow_mut();
        let wants: BTreeMap<_, _> = layers
            .iter()
            .flat_map(|(monitor, layer)| {
                layer
                    .widgets
                    .iter()
                    .map(move |widget| (widget.key.as_str(), (monitor, layer, widget)))
            })
            .collect();
        surfaces.retain(|key, surface| {
            wants.contains_key(key.as_str())
                && surface.paint.borrow().compact == compact
                && surface.paint.borrow().transparency == capabilities.transparency
        });
        for (key, (monitor, layer, widget)) in wants {
            let paint = paint_for(layer, widget, capabilities, compact);
            let surface = surfaces
                .entry(key.to_owned())
                .or_insert_with(|| Surface::new(app, paint.clone(), capabilities));
            surface.update(paint, widget.geometry, monitor, capabilities.click_through);
        }
    });
}

pub fn surface_count() -> usize {
    SURFACES.with(|surfaces| {
        surfaces
            .borrow()
            .values()
            .filter(|surface| surface.window.is_visible())
            .count()
    })
}

pub fn clear() {
    SURFACES.with(|surfaces| surfaces.borrow_mut().clear());
}

fn paint_for(
    layer: &Layer,
    widget: &Widget,
    capabilities: &HudCapabilities,
    compact: bool,
) -> Paint {
    Paint {
        rows: widget.rows.clone(),
        extra: widget.extra,
        cols: widget.layout.cols,
        size: layer.size,
        style: layer.style,
        opacity: widget.opacity,
        smart: widget.smart,
        glass: widget.glass && !layer.editing && !compact,
        transparency: capabilities.transparency,
        compact,
    }
}

fn rgba(context: &cairo::Context, color: u32, alpha: f64) {
    context.set_source_rgba(
        f64::from((color >> 16) & 255) / 255.0,
        f64::from((color >> 8) & 255) / 255.0,
        f64::from(color & 255) / 255.0,
        alpha,
    );
}

fn rounded(context: &cairo::Context, x: f64, y: f64, w: f64, h: f64, radius: f64) {
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    let pi = std::f64::consts::PI;
    context.new_sub_path();
    context.arc(x + w - r, y + r, r, -pi / 2.0, 0.0);
    context.arc(x + w - r, y + h - r, r, 0.0, pi / 2.0);
    context.arc(x + r, y + h - r, r, pi / 2.0, pi);
    context.arc(x + r, y + r, r, pi, pi * 1.5);
    context.close_path();
}

fn icon(context: &cairo::Context, kind: &str, color: u32, x: f64, y: f64, size: f64) {
    let index = icon_index(kind);
    ICONS.with(|icons| {
        if let Some(mask) = icons.get(index) {
            if context.save().is_err() {
                return;
            }
            context.translate(x, y);
            context.scale(size / 64.0, size / 64.0);
            rgba(context, color, 1.0);
            let _ = context.mask_surface(mask, 0.0, 0.0);
            let _ = context.restore();
        }
    });
}

fn width(context: &cairo::Context, text: &str) -> f64 {
    context
        .text_extents(text)
        .map_or(0.0, |extents| extents.x_advance())
}

fn text(context: &cairo::Context, value: &str, x: f64, y: f64, max: f64) {
    if max <= 0.0 {
        return;
    }
    let mut fitted = value.replace('\0', "�");
    if width(context, &fitted) > max {
        while fitted.pop().is_some() && width(context, &format!("{fitted}…")) > max {}
        fitted.push('…');
    }
    context.move_to(x, y);
    let _ = context.show_text(&fitted);
}

#[test]
fn only_critical_cells_become_opaque() {
    use crate::domain::Level;
    let row = |level, charging| Row {
        id: "test".into(),
        name: "Test".into(),
        icon: "headset".into(),
        level,
        charging,
        low: true,
        runtime: None,
        mic_muted: None,
        mic_highlight: false,
        demo: true,
    };
    let mut paint = Paint {
        rows: vec![
            row(Level::Percent(20), false),
            row(Level::Percent(21), false),
            row(Level::Percent(10), true),
            row(Level::Tier(0), false),
            row(Level::Tier(1), false),
        ],
        extra: 2,
        cols: 2,
        size: 100,
        style: 0,
        opacity: 40,
        smart: true,
        glass: false,
        transparency: true,
        compact: false,
    };
    let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 400, 150).unwrap();
    for smart in [true, false] {
        paint.smart = smart;
        render(&cairo::Context::new(&surface).unwrap(), &paint, 400, 150);
        let pixels = surface.data().unwrap();
        for (i, critical) in [true, false, false, true, false, false]
            .into_iter()
            .enumerate()
        {
            let offset = ((i / 2 * 50 + 25) * 400 + (i % 2 * 200 + 5)) * 4;
            let argb = u32::from_ne_bytes(pixels[offset..offset + 4].try_into().unwrap());
            assert_eq!(
                argb >> 24,
                if critical && smart { 255 } else { 102 },
                "cell {i}"
            );
        }
    }
}

fn render(context: &cairo::Context, paint: &Paint, width_px: i32, height_px: i32) {
    if width_px <= 0 || height_px <= 0 {
        return;
    }
    context.set_operator(cairo::Operator::Source);
    rgba(
        context,
        BACKGROUND,
        if paint.transparency { 0.0 } else { 1.0 },
    );
    let _ = context.paint();
    context.set_operator(cairo::Operator::Over);
    let cells = (paint.rows.len() + usize::from(paint.extra > 0)).max(1);
    let rows = cells.div_ceil(paint.cols.max(1));
    let w = f64::from(width_px) / paint.cols.max(1) as f64;
    let h = f64::from(height_px) / rows as f64;
    let zoom = f64::from(paint.size) / 100.0;
    let charge = crate::hud_runtime::charge_style(paint.style);
    let alpha = if paint.transparency {
        f64::from(paint.opacity) / 100.0
    } else {
        1.0
    };
    // Draw one opaque group and apply opacity once, so text and icon contrast
    // match the native Windows version.
    context.push_group();
    let mut highlights = Vec::new();
    let mut opaque = Vec::new();
    for index in 0..cells {
        let x = (index % paint.cols.max(1)) as f64 * w;
        let y = (index / paint.cols.max(1)) as f64 * h;
        let boosted = paint
            .rows
            .get(index)
            .is_some_and(|r| r.needs_full_opacity(paint.smart));
        if boosted && alpha < 1.0 {
            opaque.push((x, y));
        }
        rounded(
            context,
            x + 1.0,
            y + 1.0,
            (w - 2.0).max(1.0),
            (h - 2.0).max(1.0),
            11.0 * zoom,
        );
        rgba(
            context,
            BACKGROUND,
            if paint.glass && !boosted { 0.86 } else { 1.0 },
        );
        if paint.glass {
            let _ = context.fill_preserve();
            rgba(context, 0x5c7075, 0.9);
            context.set_line_width(1.0);
            let _ = context.stroke();
        } else {
            let _ = context.fill();
        }
        context.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
        let label_font = if paint.style == 2 {
            charge.font * zoom
        } else {
            16.0 * zoom
        }
        .min(h * 0.56);
        context.set_font_size(label_font);
        let detailed = paint.style == 1 && h >= 48.0 * zoom;
        let center = if detailed {
            y + 20.0 * zoom
        } else {
            y + h * 0.5
        };
        let baseline = center
            + if paint.style == 2 {
                label_font * 0.3125
            } else {
                5.0 * zoom
            };
        let inset = charge.inset * zoom;
        let Some(row) = paint.rows.get(index) else {
            let content = if paint.extra > 0 {
                format!("+{}", paint.extra)
            } else {
                crate::i18n::tr("ui.sin_lectura").to_owned()
            };
            rgba(context, TEXT, 1.0);
            text(
                context,
                &content,
                x + ((w - width(context, &content)) / 2.0).max(inset),
                baseline,
                w - 2.0 * inset,
            );
            continue;
        };
        let value = crate::hud_runtime::charge_label(&row.level, row.charging, row.low);
        let status = width(context, &value);
        let icon_size = (charge.icon * zoom).min(h - 4.0);
        let gap = charge.gap * zoom;
        let mic_size = charge.mic * zoom;
        let mic_space = if row.mic_muted.is_some() {
            mic_size + gap
        } else {
            0.0
        };
        let left = if paint.style != 2 {
            x + inset
        } else {
            x + ((w - icon_size - gap - status - mic_space) / 2.0).max(inset)
        };
        let right = if paint.style != 2 {
            x + w - inset
        } else {
            (left + icon_size + gap + status + mic_space).min(x + w - inset)
        };
        let color = if row.level.score() <= 20 {
            CRITICAL
        } else if row.level.score() <= 40 {
            LOW
        } else {
            GOOD
        };
        let radius = (icon_size / 2.0 - zoom).max(0.0);
        let start = -std::f64::consts::FRAC_PI_2;
        context.set_line_width((2.0 * zoom).max(1.0));
        rgba(context, 0x303b49, 1.0);
        context.arc(
            left + icon_size / 2.0,
            center,
            radius,
            start,
            start + std::f64::consts::TAU,
        );
        let _ = context.stroke();
        if row.level.score() > 0 {
            rgba(context, color, 1.0);
            context.arc(
                left + icon_size / 2.0,
                center,
                radius,
                start,
                start + std::f64::consts::TAU * f64::from(row.level.score().min(100)) / 100.0,
            );
            let _ = context.stroke();
        }
        let inset_icon = (5.0 * zoom).min(icon_size / 4.0);
        icon(
            context,
            &row.icon,
            TEXT,
            left + inset_icon,
            center - icon_size / 2.0 + inset_icon,
            icon_size - 2.0 * inset_icon,
        );
        if let Some(muted) = row.mic_muted {
            let kind = if muted { "micOff" } else { "mic" };
            let color = if muted { CRITICAL } else { TEXT };
            let x = right - mic_size;
            let y = center - mic_size / 2.0;
            if row.mic_highlight && !boosted && alpha < 1.0 {
                highlights.push((kind, color, x, y, mic_size));
            } else {
                icon(context, kind, color, x, y, mic_size);
            }
        }
        let right = right - mic_space;
        rgba(context, color, 1.0);
        text(context, &value, right - status, baseline, status + 1.0);
        if paint.style != 2 {
            rgba(context, TEXT, 1.0);
            text(
                context,
                &row.name,
                left + icon_size + gap,
                baseline,
                right - status - left - icon_size - 2.0 * gap,
            );
        }
        if detailed {
            let runtime = crate::hud_runtime::label(row.runtime.as_ref(), row.charging);
            context.set_font_size(11.0 * zoom);
            let runtime_width = width(context, &runtime).min((w - 2.0 * inset) / 2.0);
            let bar_left = left + icon_size + gap;
            let bar_width = (x + w - inset - runtime_width - gap - bar_left).max(0.0);
            rgba(context, 0x303b49, 1.0);
            context.rectangle(bar_left, y + 42.0 * zoom, bar_width, 3.0 * zoom);
            let _ = context.fill();
            rgba(context, color, 1.0);
            context.rectangle(
                bar_left,
                y + 42.0 * zoom,
                bar_width * f64::from(row.level.score().min(100)) / 100.0,
                3.0 * zoom,
            );
            let _ = context.fill();
            rgba(context, TEXT, 1.0);
            text(
                context,
                &runtime,
                x + w - inset - runtime_width,
                y + 47.0 * zoom,
                runtime_width,
            );
        }
    }
    if context.pop_group_to_source().is_ok() {
        if opaque.is_empty() {
            let _ = context.paint_with_alpha(alpha);
        } else {
            // Reuse the same surface. Clip to whole cells, including multi-column layouts.
            for full in [true, false] {
                let _ = context.save();
                context.set_fill_rule(cairo::FillRule::EvenOdd);
                if !full {
                    context.rectangle(0.0, 0.0, f64::from(width_px), f64::from(height_px));
                }
                for &(x, y) in &opaque {
                    context.rectangle(
                        x.round(),
                        y.round(),
                        (x + w).round() - x.round(),
                        (y + h).round() - y.round(),
                    );
                }
                context.clip();
                let _ = context.paint_with_alpha(if full { 1.0 } else { alpha });
                let _ = context.restore();
            }
        }
        for (kind, color, x, y, size) in highlights {
            icon(context, kind, color, x, y, size);
        }
    }
}
