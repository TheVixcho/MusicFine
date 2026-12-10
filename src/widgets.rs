//! Componentes de UI mínimos con el estilo de SourceOpenFilm.
use crate::theme;
use eframe::egui::{self, Color32, RichText, Rounding, Sense, Stroke, Ui, Vec2};

pub fn chip(ui: &mut Ui, selected: bool, label: &str) -> egui::Response {
    let fill = if selected { theme::ACCENT.linear_multiply(0.28) } else { theme::BG_WIDGET };
    let stroke = if selected { Stroke::new(1.0_f32, theme::ACCENT) } else { Stroke::new(1.0_f32, theme::BORDER) };
    let text = RichText::new(label).size(12.0).color(if selected { theme::TEXT } else { theme::TEXT_MUTED });
    ui.add(
        egui::Button::new(text)
            .fill(fill)
            .stroke(stroke)
            .rounding(Rounding::same(theme::radius::PILL))
            .min_size(Vec2::new(0.0, theme::size::CONTROL_SM)),
    )
}

pub fn primary(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
            .fill(theme::ACCENT)
            .rounding(Rounding::same(theme::radius::MD))
            .min_size(Vec2::new(0.0, theme::size::CONTROL)),
    )
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Play, Pause, Prev, Next, ChevronUp, ChevronDown, ChevronRight, Note, Heart,
    Gear, Sliders, Folder, Video, Spotify, Download, Star, Keyboard, Info, List, Check,
}

fn tri(p: [egui::Pos2; 3], col: Color32) -> egui::Shape {
    egui::Shape::convex_polygon(p.to_vec(), col, Stroke::NONE)
}

/// Dibuja un icono vectorial centrado en `c` (sin depender de glifos de la fuente).
pub fn paint_icon(p: &egui::Painter, icon: Icon, c: egui::Pos2, s: f32, col: Color32) {
    let h = s / 2.0;
    match icon {
        Icon::Play => { p.add(tri([c + egui::vec2(-h * 0.7, -h), c + egui::vec2(-h * 0.7, h), c + egui::vec2(h, 0.0)], col)); }
        Icon::Pause => {
            for dx in [-h * 0.55, h * 0.55] {
                p.rect_filled(egui::Rect::from_center_size(c + egui::vec2(dx, 0.0), Vec2::new(h * 0.6, s)), Rounding::same(1.0), col);
            }
        }
        Icon::Prev => {
            p.rect_filled(egui::Rect::from_center_size(c + egui::vec2(-h * 0.8, 0.0), Vec2::new(h * 0.3, s)), Rounding::same(1.0), col);
            p.add(tri([c + egui::vec2(h, -h), c + egui::vec2(h, h), c + egui::vec2(-h * 0.6, 0.0)], col));
        }
        Icon::Next => {
            p.rect_filled(egui::Rect::from_center_size(c + egui::vec2(h * 0.8, 0.0), Vec2::new(h * 0.3, s)), Rounding::same(1.0), col);
            p.add(tri([c + egui::vec2(-h, -h), c + egui::vec2(-h, h), c + egui::vec2(h * 0.6, 0.0)], col));
        }
        Icon::ChevronUp | Icon::ChevronDown => {
            let d = if icon == Icon::ChevronUp { -1.0 } else { 1.0 };
            let st = Stroke::new(2.0_f32, col);
            p.line_segment([c + egui::vec2(-h, -h * 0.4 * d), c + egui::vec2(0.0, h * 0.4 * d)], st);
            p.line_segment([c + egui::vec2(0.0, h * 0.4 * d), c + egui::vec2(h, -h * 0.4 * d)], st);
        }
        Icon::Heart => {
            let r = h * 0.52;
            p.circle_filled(c + egui::vec2(-r * 0.95, -h * 0.25), r, col);
            p.circle_filled(c + egui::vec2(r * 0.95, -h * 0.25), r, col);
            p.add(tri([c + egui::vec2(-h * 0.98, -h * 0.05), c + egui::vec2(h * 0.98, -h * 0.05), c + egui::vec2(0.0, h * 0.95)], col));
        }
        Icon::ChevronRight => {
            let st = Stroke::new(2.0_f32, col);
            p.line_segment([c + egui::vec2(-h * 0.3, -h * 0.7), c + egui::vec2(h * 0.35, 0.0)], st);
            p.line_segment([c + egui::vec2(h * 0.35, 0.0), c + egui::vec2(-h * 0.3, h * 0.7)], st);
        }
        Icon::Gear => {
            let st = Stroke::new(h * 0.32, col);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                let d = egui::vec2(a.cos(), a.sin());
                p.line_segment([c + d * h * 0.55, c + d * h * 0.98], st);
            }
            p.circle_stroke(c, h * 0.55, Stroke::new(h * 0.3, col));
        }
        Icon::Sliders => {
            let st = Stroke::new(1.6_f32, col);
            for (i, k) in [-0.6f32, 0.0, 0.6].iter().enumerate() {
                let y = c.y + k * h;
                p.line_segment([egui::pos2(c.x - h, y), egui::pos2(c.x + h, y)], st);
                let kx = [0.4f32, -0.45, 0.15][i];
                p.circle_filled(egui::pos2(c.x + kx * h, y), h * 0.26, col);
            }
        }
        Icon::Folder => {
            let body = egui::Rect::from_min_max(c + egui::vec2(-h, -h * 0.45), c + egui::vec2(h, h * 0.8));
            let tab = egui::Rect::from_min_max(c + egui::vec2(-h, -h * 0.8), c + egui::vec2(-h * 0.1, -h * 0.3));
            p.rect_filled(tab, Rounding::same(1.5), col);
            p.rect_filled(body, Rounding::same(2.0), col);
        }
        Icon::Video => {
            let r = egui::Rect::from_center_size(c, Vec2::new(s * 1.05, s * 0.75));
            p.rect_filled(r, Rounding::same(s * 0.2), col);
            p.add(tri([c + egui::vec2(-h * 0.3, -h * 0.38), c + egui::vec2(-h * 0.3, h * 0.38), c + egui::vec2(h * 0.4, 0.0)], theme::BG_DARK));
        }
        Icon::Spotify => {
            p.circle_filled(c, h, col);
            let st = Stroke::new(h * 0.16, theme::BG_DARK);
            for (k, w) in [(-0.3f32, 0.62f32), (0.05, 0.5), (0.38, 0.38)] {
                let y = c.y + k * h;
                let pts: Vec<egui::Pos2> = (0..=8).map(|i| {
                    let t = i as f32 / 8.0 * 2.0 - 1.0;
                    egui::pos2(c.x + t * w * h, y - (1.0 - t * t) * h * 0.16)
                }).collect();
                p.add(egui::Shape::line(pts, st));
            }
        }
        Icon::Download => {
            let st = Stroke::new(2.0_f32, col);
            p.line_segment([c + egui::vec2(0.0, -h), c + egui::vec2(0.0, h * 0.35)], st);
            p.line_segment([c + egui::vec2(-h * 0.5, -h * 0.15), c + egui::vec2(0.0, h * 0.35)], st);
            p.line_segment([c + egui::vec2(h * 0.5, -h * 0.15), c + egui::vec2(0.0, h * 0.35)], st);
            p.line_segment([c + egui::vec2(-h, h * 0.9), c + egui::vec2(h, h * 0.9)], st);
        }
        Icon::Star => {
            let pts: Vec<egui::Pos2> = (0..10).map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { h } else { h * 0.45 };
                c + egui::vec2(a.cos(), a.sin()) * r
            }).collect();
            // Estrella = 5 triángulos desde el centro (el polígono no es convexo).
            for i in 0..10 {
                p.add(tri([c, pts[i], pts[(i + 1) % 10]], col));
            }
        }
        Icon::Keyboard => {
            let r = egui::Rect::from_center_size(c, Vec2::new(s * 1.1, s * 0.7));
            p.rect_stroke(r, Rounding::same(2.0), Stroke::new(1.5_f32, col));
            for row in 0..2 {
                for k in 0..4 {
                    let pc = egui::pos2(r.left() + r.width() * (0.2 + k as f32 * 0.2), r.top() + r.height() * (0.32 + row as f32 * 0.3));
                    p.circle_filled(pc, 1.1, col);
                }
            }
        }
        Icon::Info => {
            p.circle_stroke(c, h * 0.92, Stroke::new(1.6_f32, col));
            p.circle_filled(c + egui::vec2(0.0, -h * 0.42), h * 0.13, col);
            p.line_segment([c + egui::vec2(0.0, -h * 0.12), c + egui::vec2(0.0, h * 0.5)], Stroke::new(1.8_f32, col));
        }
        Icon::List => {
            for k in [-0.6f32, 0.0, 0.6] {
                p.circle_filled(c + egui::vec2(-h * 0.8, k * h), h * 0.14, col);
                p.line_segment([c + egui::vec2(-h * 0.45, k * h), c + egui::vec2(h, k * h)], Stroke::new(1.8_f32, col));
            }
        }
        Icon::Check => {
            let st = Stroke::new(2.0_f32, col);
            p.line_segment([c + egui::vec2(-h * 0.75, 0.0), c + egui::vec2(-h * 0.2, h * 0.55)], st);
            p.line_segment([c + egui::vec2(-h * 0.2, h * 0.55), c + egui::vec2(h * 0.8, -h * 0.5)], st);
        }
        Icon::Note => {
            p.circle_filled(c + egui::vec2(-h * 0.35, h * 0.6), h * 0.38, col);
            p.line_segment([c + egui::vec2(0.0, h * 0.6), c + egui::vec2(0.0, -h * 0.8)], Stroke::new(2.0_f32, col));
            p.line_segment([c + egui::vec2(0.0, -h * 0.8), c + egui::vec2(h * 0.7, -h * 0.5)], Stroke::new(2.0_f32, col));
        }
    }
}

/// Curvas de animación.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Botón redondo con icono vectorial; crece un poco al pasar el ratón y se hunde al pulsarlo.
pub fn round_btn(ui: &mut Ui, icon: Icon, size: f32, filled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.14);
    let press = ui.ctx().animate_bool_with_time(resp.id.with("press"), resp.is_pointer_button_down_on(), 0.08);
    let scale = 1.0 + 0.07 * hov - 0.1 * press;
    let base = if filled { theme::ACCENT } else { theme::BG_WIDGET };
    let hover = if filled { theme::ACCENT.linear_multiply(1.15) } else { theme::BG_WIDGET_HOVER };
    let bg = lerp_color(base, hover, hov);
    ui.painter().circle_filled(rect.center(), size / 2.0 * scale, bg);
    let col = if filled { Color32::WHITE } else { theme::TEXT };
    paint_icon(ui.painter(), icon, rect.center(), size * 0.38 * scale, col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Barra de progreso/seek: devuelve Some(fracción) cuando el usuario suelta o arrastra.
pub fn seek_bar(ui: &mut Ui, frac: f32, width: f32) -> Option<f32> {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 14.0), Sense::click_and_drag());
    let bar = egui::Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 4.0));
    ui.painter().rect_filled(bar, Rounding::same(2.0), theme::BG_WIDGET);
    let shown = if resp.dragged() || resp.clicked() {
        resp.interact_pointer_pos().map(|p| ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0)).unwrap_or(frac)
    } else {
        frac
    };
    let mut fill = bar;
    fill.set_width(bar.width() * shown.clamp(0.0, 1.0));
    ui.painter().rect_filled(fill, Rounding::same(2.0), theme::ACCENT);
    if resp.hovered() || resp.dragged() {
        ui.painter().circle_filled(egui::pos2(fill.right(), bar.center().y), 5.0, theme::TEXT);
    }
    if resp.drag_stopped() || resp.clicked() { Some(shown) } else { None }
}

/// Slider de efecto: etiqueta + slider + porcentaje.
pub fn fx_slider(ui: &mut Ui, label: &str, value: &mut f32) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_sized([78.0, 20.0], egui::Label::new(RichText::new(label).size(12.0).color(theme::TEXT_MUTED)));
        changed = ui.add(egui::Slider::new(value, 0.0..=100.0).show_value(false)).changed();
        ui.label(RichText::new(format!("{:.0} %", value)).size(12.0).color(if *value > 0.0 { theme::ACCENT } else { theme::TEXT_MUTED }));
    });
    changed
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// Arco giratorio (indicador de carga).
pub fn spinner(p: &egui::Painter, c: egui::Pos2, radius: f32, col: Color32, time: f64) {
    let start = (time * 5.0) as f32;
    let sweep = 4.2 + 1.2 * ((time * 2.3).sin() as f32);
    let n = 24;
    let pts: Vec<egui::Pos2> = (0..=n).map(|i| {
        let a = start + sweep * i as f32 / n as f32;
        c + egui::vec2(a.cos(), a.sin()) * radius
    }).collect();
    p.circle_stroke(c, radius, Stroke::new(1.5_f32, col.linear_multiply(0.18)));
    p.add(egui::Shape::line(pts, Stroke::new(2.2_f32, col)));
}

/// Barra de progreso indeterminada (un tramo que va y viene) mientras se carga.
pub fn indeterminate_bar(ui: &mut Ui, width: f32, time: f64) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 14.0), Sense::hover());
    let bar = egui::Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 4.0));
    ui.painter().rect_filled(bar, Rounding::same(2.0), theme::BG_WIDGET);
    let k = (0.5 + 0.5 * (time * 2.2).sin()) as f32;
    let seg_w = bar.width() * 0.28;
    let x = bar.left() + (bar.width() - seg_w) * ease_out(k);
    let seg = egui::Rect::from_min_size(egui::pos2(x, bar.top()), Vec2::new(seg_w, bar.height()));
    ui.painter().rect_filled(seg, Rounding::same(2.0), theme::ACCENT);
}

/// Barras de ecualizador animadas (indicador de "sonando"). Con `active = false` quedan quietas y bajas.
pub fn eq_bars(p: &egui::Painter, c: egui::Pos2, size: f32, col: Color32, time: f64, active: bool) {
    let n = 4;
    let bw = size / (n as f32 * 1.7);
    let gap = bw * 0.7;
    let total = n as f32 * bw + (n - 1) as f32 * gap;
    let bottom = c.y + size / 2.0;
    for i in 0..n {
        let k = if active {
            let f = [5.3, 7.1, 4.4, 6.2][i];
            let ph = [0.0, 1.3, 2.1, 0.7][i];
            0.25 + 0.75 * (0.5 + 0.5 * ((time * f + ph).sin() * 0.6 + (time * f * 0.53 + ph * 2.0).sin() * 0.4)) as f32
        } else {
            [0.35, 0.55, 0.3, 0.45][i]
        };
        let x = c.x - total / 2.0 + i as f32 * (bw + gap);
        let r = egui::Rect::from_min_max(egui::pos2(x, bottom - size * k), egui::pos2(x + bw, bottom));
        p.rect_filled(r, Rounding::same(bw / 2.0), col);
    }
}

// ── Componentes de Ajustes (mismo lenguaje que SourceOpenFilm) ──────────────

/// Icono en línea (ocupa un hueco cuadrado en el layout).
pub fn icon(ui: &mut Ui, icon: Icon, size: f32, col: Color32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), icon, r.center(), size * 0.8, col);
    resp
}

/// Cabecera de página: icono + título (+ subtítulo) y acciones a la derecha.
pub fn page_header(ui: &mut Ui, ic: Icon, title: &str, subtitle: Option<&str>, actions: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        icon(ui, ic, 28.0, theme::ACCENT);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new(title).strong().size(20.0));
            if let Some(s) = subtitle {
                ui.label(RichText::new(s).size(12.0).color(theme::TEXT_MUTED));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
    });
    ui.add_space(theme::space::MD);
}

/// Sección plegable: chevrón + icono + título, cuerpo debajo y una línea fina al final.
/// El estado abierto/cerrado se recuerda entre sesiones.
pub fn section<R>(ui: &mut Ui, id: impl std::hash::Hash, ic: Icon, title: &str, subtitle: Option<&str>,
                  default_open: bool, body: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let id = ui.make_persistent_id(("mf_section", id));
    let mut open = ui.data_mut(|d| *d.get_persisted_mut_or(id, default_open));
    let (row, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::size::CONTROL), Sense::click());
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(id, open));
    }
    let hov = ui.ctx().animate_bool_with_time(id.with("hov"), resp.hovered(), 0.12);
    let rot = ui.ctx().animate_bool_with_time(id.with("open"), open, 0.18);
    let p = ui.painter();
    p.rect_filled(row, Rounding::same(theme::radius::MD), theme::BG_WIDGET.gamma_multiply(hov));
    let mut x = row.left() + 12.0;
    // Chevrón que gira al abrir.
    let cc = egui::pos2(x, row.center().y);
    let a = rot * std::f32::consts::FRAC_PI_2;
    let rotv = |v: Vec2| Vec2::new(v.x * a.cos() - v.y * a.sin(), v.x * a.sin() + v.y * a.cos());
    let st = Stroke::new(1.8_f32, theme::TEXT_MUTED);
    p.line_segment([cc + rotv(Vec2::new(-2.5, -5.0)), cc + rotv(Vec2::new(3.0, 0.0))], st);
    p.line_segment([cc + rotv(Vec2::new(3.0, 0.0)), cc + rotv(Vec2::new(-2.5, 5.0))], st);
    x += 18.0;
    paint_icon(p, ic, egui::pos2(x + 8.0, row.center().y), 14.0, theme::ACCENT);
    x += 26.0;
    let g = p.layout_no_wrap(title.to_string(), egui::FontId::proportional(14.0), theme::TEXT);
    let gw = g.size().x;
    p.galley(egui::pos2(x, row.center().y - g.size().y / 2.0), g, theme::TEXT);
    if let Some(sub) = subtitle {
        let sg = p.layout_no_wrap(sub.to_string(), egui::FontId::proportional(11.5), theme::TEXT_MUTED);
        p.galley(egui::pos2(x + gw + 10.0, row.center().y - sg.size().y / 2.0), sg, theme::TEXT_MUTED);
    }
    let r = if open || rot > 0.0 {
        ui.add_space(4.0);
        let r = ui.scope(|ui| {
            ui.set_opacity(ease_out(rot));
            ui.indent(id.with("body"), body).inner
        }).inner;
        ui.add_space(theme::space::SM);
        Some(r)
    } else {
        None
    };
    let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0_f32, theme::BORDER));
    ui.add_space(4.0);
    r
}

/// Fila de propiedad: etiqueta atenuada a la izquierda (ancho fijo) y el control a la derecha.
pub fn prop_row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let w = 190.0_f32.min(ui.available_width() * 0.42);
        ui.add_sized([w, theme::size::CONTROL_SM], egui::Label::new(RichText::new(label).size(13.0).color(theme::TEXT_MUTED)).truncate());
        add(ui)
    }).inner
}

/// Texto de ayuda pequeño.
pub fn hint(ui: &mut Ui, text: impl Into<String>) {
    ui.add(egui::Label::new(RichText::new(text.into()).size(11.5).color(theme::TEXT_MUTED)).wrap());
}

/// Insignia redondeada.
pub fn badge(ui: &mut Ui, text: &str, col: Color32) {
    egui::Frame::none()
        .fill(col.linear_multiply(0.18))
        .stroke(Stroke::new(1.0_f32, col.linear_multiply(0.6)))
        .rounding(Rounding::same(theme::radius::PILL))
        .inner_margin(egui::Margin::symmetric(8.0, 2.0))
        .show(ui, |ui| { ui.label(RichText::new(text).size(11.0).color(col)); });
}

/// Interruptor animado (on/off). Devuelve true si cambió.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> bool {
    let size = Vec2::new(38.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() { *on = !*on; }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.16);
    let bg = lerp_color(theme::BG_WIDGET_HOVER, theme::ACCENT, t);
    ui.painter().rect_filled(rect, Rounding::same(11.0), bg);
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, ease_out(t));
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 8.0, Color32::WHITE);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Fila de navegación lateral (Ajustes): icono + texto, barra de acento si está seleccionada.
pub fn nav_row(ui: &mut Ui, ic: Icon, label: &str, selected: bool, attention: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    let sel = ui.ctx().animate_bool_with_time(resp.id.with("sel"), selected, 0.18);
    let p = ui.painter();
    p.rect_filled(rect, Rounding::same(theme::radius::MD),
        lerp_color(theme::BG_WIDGET.gamma_multiply(hov), theme::ACCENT.linear_multiply(0.2), sel));
    if sel > 0.0 {
        let bh = (rect.height() - 16.0) * ease_out(sel);
        let bar = egui::Rect::from_center_size(egui::pos2(rect.left() + 1.5, rect.center().y), Vec2::new(3.0, bh));
        p.rect_filled(bar, Rounding::same(2.0), theme::ACCENT);
    }
    let tint = lerp_color(theme::TEXT_MUTED, theme::ACCENT, sel);
    paint_icon(p, ic, egui::pos2(rect.left() + 20.0, rect.center().y), 14.0, tint);
    let col = lerp_color(theme::TEXT, Color32::WHITE, sel);
    p.text(egui::pos2(rect.left() + 38.0, rect.center().y), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(13.5), col);
    if attention {
        p.circle_filled(egui::pos2(rect.right() - 12.0, rect.center().y), 4.0, theme::AMBER);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
