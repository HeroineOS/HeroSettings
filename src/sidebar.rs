//! The page list: group headings, an icon and a name per page, and a
//! highlight that springs to the chosen one.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use heroui::fltk::draw;
use heroui::fltk::enums::{Align, Color, Event, FrameType};
use heroui::fltk::frame::Frame;
use heroui::fltk::prelude::*;
use heroui::prelude::*;
use heroui::widgets::mix;

pub const ITEM_H: i32 = 30;
pub const GAP: i32 = 2;
pub const HEAD_H: i32 = 28;

pub enum Row {
    #[allow(dead_code)]
    Heading(&'static str),
    Page { icon: &'static str, name: &'static str },
}

/// (y, h) of each row.
fn layout(rows: &[Row]) -> Vec<(i32, i32)> {
    let mut y = 0;
    rows.iter()
        .map(|r| {
            let h = if matches!(r, Row::Heading(_)) { HEAD_H } else { ITEM_H };
            let at = (y, h);
            y += h + GAP;
            at
        })
        .collect()
}

pub fn height(rows: &[Row]) -> i32 {
    layout(rows).last().map_or(0, |(y, h)| y + h)
}

/// `selected` is a row index; `on_select` gets the row index of a page.
pub fn sidebar<S: 'static, M: 'static>(
    rows: Vec<Row>,
    selected: impl Fn(&S) -> usize + 'static,
    on_select: impl Fn(usize) -> M + 'static,
) -> Element<S, M> {
    Element::new(move |ctx| {
        let slots = Rc::new(layout(&rows));
        let rows = Rc::new(rows);
        let pos = heroui::anim::Tween::new(-100.0);
        let hover: Rc<RefCell<heroui::hover::HoverFade>> = Rc::default();
        let mut f = Frame::default();
        f.set_frame(FrameType::NoBox);
        {
            let (slots, rows, pos, hover) = (slots.clone(), rows.clone(), pos.clone(), hover.clone());
            f.draw(move |f| {
                let t = heroui::theme::current();
                let hv = hover.borrow();
                let at = pos.get();
                draw::set_font(t.font(), t.font_size);
                for (i, row) in rows.iter().enumerate() {
                    let (y, h) = slots[i];
                    match row {
                        Row::Heading(name) => {
                            draw::set_draw_color(t.text_dim);
                            draw::draw_text2(&name.to_uppercase(), f.x() + 10, f.y() + y, f.w() - 10, h, Align::Left | Align::Bottom);
                        }
                        Row::Page { icon, name } => {
                            let bg = mix(t.background, t.surface_alt, hv.amount(i) as f32);
                            heroui::fx::fill_rounded(f.x() as f64, (f.y() + y) as f64, f.w() as f64, h as f64, t.radius.min(h / 2) as f64, bg, 1.0);
                            let _ = icon;
                            let _ = name;
                        }
                    }
                }
                heroui::fx::fill_rounded(f.x() as f64, f.y() as f64 + at, f.w() as f64, ITEM_H as f64, t.radius.min(ITEM_H / 2) as f64, t.accent, 1.0);
                for (i, row) in rows.iter().enumerate() {
                    if let Row::Page { icon, name } = row {
                        let (y, h) = slots[i];
                        let cover = (1.0 - (y as f64 - at).abs() / h as f64).clamp(0.0, 1.0) as f32;
                        let fg = mix(t.text, t.accent_text, cover);
                        let bg = mix(mix(t.background, t.surface_alt, hv.amount(i) as f32), t.accent, cover);
                        glyph(icon, f.x() + 10, f.y() + y + (h - 16) / 2, 16, fg, bg);
                        draw::set_draw_color(fg);
                        draw::draw_text2(name, f.x() + 36, f.y() + y, f.w() - 40, h, Align::Left);
                    }
                }
            });
        }
        let emit = ctx.emitter();
        {
            let (slots, rows, hover) = (slots.clone(), rows.clone(), hover.clone());
            let pressed = Cell::new(None);
            f.handle(move |f, ev| {
                let py = heroui::fltk::app::event_y() - f.y();
                let at = (0..rows.len()).find(|&i| {
                    let (y, h) = slots[i];
                    matches!(rows[i], Row::Page { .. }) && py >= y && py < y + h
                });
                match ev {
                    Event::Enter | Event::Move => {
                        hover.borrow_mut().set(at, &f.as_base_widget());
                        true
                    }
                    Event::Leave => {
                        hover.borrow_mut().set(None, &f.as_base_widget());
                        true
                    }
                    Event::Push => {
                        pressed.set(at);
                        true
                    }
                    Event::Released => {
                        if let Some(i) = pressed.take().filter(|&i| Some(i) == at) {
                            emit(on_select(i));
                        }
                        true
                    }
                    _ => false,
                }
            });
        }
        let w = f.clone();
        ctx.bind(move |s| {
            let target = slots.get(selected(s)).map_or(0, |(y, _)| *y) as f64;
            if pos.target() == target && pos.get() >= 0.0 {
                return;
            }
            let mut w = w.clone();
            if pos.get() < 0.0 || !w.visible_r() {
                pos.set(target);
                w.redraw();
            } else {
                let w2 = w.clone();
                pos.spring_to(target, heroui::anim::Spring::SNAPPY, move || w2.clone().redraw());
            }
        });
        f.as_base_widget()
    })
}

/// A small icon: HeroUI's line icons where there is one, else drawn here.
fn glyph(name: &str, x: i32, y: i32, s: i32, c: Color, bg: Color) {
    let builtin = match name {
        "notifications" => "bell",
        "sound" => "volume-high",
        "network" => "network-wireless",
        "power" => "battery",
        "launcher" => "search",
        "speed" => "cpu",
        other => other,
    };
    if heroui::icons::draw(builtin, x, y, s, c) {
        return;
    }
    let (fx, fy, fs) = (x as f64, y as f64, s as f64);
    use heroui::fx::{fill_circle, fill_rounded};
    match name {
        "theme" => {
            fill_circle(fx + fs / 2.0, fy + fs / 2.0, fs / 2.0, c, 1.0);
            for (dx, dy) in [(0.3, 0.38), (0.55, 0.28), (0.7, 0.5)] {
                fill_circle(fx + fs * dx, fy + fs * dy, fs * 0.09, bg, 1.0);
            }
        }
        "bar" => {
            fill_rounded(fx, fy + fs * 0.1, fs, fs * 0.8, 3.0, c, 0.35);
            fill_rounded(fx, fy + fs * 0.1, fs, fs * 0.3, 3.0, c, 1.0);
        }
        "wallpaper" => {
            fill_rounded(fx, fy + fs * 0.1, fs, fs * 0.8, 3.0, c, 1.0);
            fill_circle(fx + fs * 0.7, fy + fs * 0.35, fs * 0.1, bg, 1.0);
            draw::set_draw_color(bg);
            draw::draw_polygon(x + (fs * 0.1) as i32, y + (fs * 0.85) as i32, x + (fs * 0.4) as i32, y + (fs * 0.5) as i32, x + (fs * 0.7) as i32, y + (fs * 0.85) as i32);
        }
        "display" => {
            fill_rounded(fx, fy + fs * 0.1, fs, fs * 0.65, 3.0, c, 1.0);
            fill_rounded(fx + fs * 0.1, fy + fs * 0.2, fs * 0.8, fs * 0.45, 1.5, bg, 1.0);
            fill_rounded(fx + fs * 0.3, fy + fs * 0.82, fs * 0.4, fs * 0.1, 1.0, c, 1.0);
        }
        "keyboard" => {
            fill_rounded(fx, fy + fs * 0.2, fs, fs * 0.6, 3.0, c, 1.0);
            for row in 0..2 {
                for col in 0..4 {
                    fill_rounded(fx + fs * (0.12 + 0.2 * col as f64), fy + fs * (0.32 + 0.2 * row as f64), fs * 0.13, fs * 0.1, 0.5, bg, 1.0);
                }
            }
        }
        "mouse" => {
            fill_rounded(fx + fs * 0.2, fy, fs * 0.6, fs, fs * 0.3, c, 1.0);
            fill_rounded(fx + fs * 0.47, fy + fs * 0.12, fs * 0.06, fs * 0.28, 0.5, bg, 1.0);
        }
        "printers" => {
            fill_rounded(fx + fs * 0.25, fy, fs * 0.5, fs * 0.35, 1.0, c, 0.6);
            fill_rounded(fx, fy + fs * 0.3, fs, fs * 0.45, 3.0, c, 1.0);
            fill_rounded(fx + fs * 0.25, fy + fs * 0.6, fs * 0.5, fs * 0.4, 1.0, c, 1.0);
            fill_rounded(fx + fs * 0.32, fy + fs * 0.7, fs * 0.36, fs * 0.05, 0.5, bg, 1.0);
        }
        _ => fill_circle(fx + fs / 2.0, fy + fs / 2.0, fs * 0.3, c, 1.0),
    }
}
