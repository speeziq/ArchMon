/*
MIT License

Copyright (c) 2026 Speeziq

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/

pub mod about;
pub mod charts;
pub mod dashboard;
pub mod hardware;
pub mod history;
pub mod networking;
pub mod processes;
pub mod system;

use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Overview,
    Hardware,
    Processes,
    Networking,
    History,
    System,
    About,
}

impl Page {
    pub const ALL: [Self; 7] = [
        Self::Overview,
        Self::Hardware,
        Self::Processes,
        Self::Networking,
        Self::History,
        Self::System,
        Self::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Hardware => "Hardware",
            Self::Processes => "Processes",
            Self::Networking => "Networking",
            Self::History => "History",
            Self::System => "System",
            Self::About => "About",
        }
    }
}

pub fn set_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = Color32::from_rgb(13, 16, 22);
    style.visuals.window_fill = Color32::from_rgb(22, 26, 34);
    style.visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(22, 26, 34);
    style.visuals.widgets.noninteractive.bg_stroke =
        Stroke::new(1.0_f32, Color32::from_rgb(42, 48, 60));
    style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(25, 30, 39);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(35, 42, 54);
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(43, 53, 69);
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    ctx.set_style(style);
}

pub fn section(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::default()
        .fill(Color32::from_rgb(21, 25, 33))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 45, 56)))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, |ui| {
            ui.label(
                RichText::new(title)
                    .size(14.0)
                    .strong()
                    .color(Color32::from_rgb(229, 233, 241)),
            );
            ui.add_space(12.0);
            body(ui);
        });
}

pub fn metric(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    detail: &str,
    usage: Option<f32>,
    tint: Color32,
) {
    egui::Frame::default()
        .fill(Color32::from_rgb(21, 25, 33))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 45, 56)))
        .rounding(egui::Rounding::same(8.0))
        .inner_margin(egui::Margin::same(15.0))
        .show(ui, |ui| {
            ui.label(
                RichText::new(label)
                    .size(11.0)
                    .strong()
                    .color(Color32::from_rgb(140, 151, 170)),
            );
            ui.add_space(7.0);
            ui.label(
                RichText::new(value)
                    .size(25.0)
                    .strong()
                    .color(Color32::from_rgb(240, 242, 247)),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(detail)
                    .size(10.0)
                    .color(Color32::from_rgb(140, 151, 170)),
            );
            if let Some(usage) = usage {
                ui.add_space(11.0);
                ui.add(
                    egui::ProgressBar::new((usage / 100.0).clamp(0.0, 1.0))
                        .fill(tint)
                        .desired_height(5.0)
                        .show_percentage(),
                );
            }
        });
}

pub fn bytes(bytes: u64) -> String {
    crate::monitor::bytes_label(bytes)
}

pub fn rate(bytes_per_second: f64) -> String {
    crate::monitor::rate_label(bytes_per_second)
}

pub fn action_button(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    width: f32,
    height: f32,
) -> egui::Response {
    let fill = if selected {
        Color32::from_rgb(34, 48, 69)
    } else {
        Color32::from_rgb(24, 29, 38)
    };
    let border = if selected {
        Color32::from_rgb(88, 125, 179)
    } else {
        Color32::from_rgb(69, 87, 112)
    };
    ui.add_sized(
        [width, height],
        egui::Button::new(RichText::new(label).size(13.0).strong().color(if selected {
            Color32::from_rgb(240, 244, 250)
        } else {
            Color32::from_rgb(211, 221, 236)
        }))
        .fill(if selected {
            fill
        } else {
            Color32::from_rgb(29, 37, 49)
        })
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(egui::Rounding::same(8.0))
        .min_size(Vec2::new(width, height)),
    )
}

pub fn nav_item(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if selected {
            Color32::from_rgb(35, 48, 67)
        } else if response.hovered() {
            Color32::from_rgb(27, 33, 43)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter()
            .rect_filled(rect.shrink(1.0), egui::Rounding::same(9.0), fill);
        ui.painter().text(
            rect.left_center() + egui::vec2(16.0, 0.0),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(14.0),
            if selected {
                Color32::from_rgb(239, 243, 249)
            } else {
                Color32::from_rgb(166, 177, 194)
            },
        );
    }
    response
}

pub fn window_control(ui: &mut egui::Ui, label: &str, close: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(38.0, 30.0), egui::Sense::click());
    if ui.is_rect_visible(rect) && (response.hovered() || response.is_pointer_button_down_on()) {
        let fill = if close {
            Color32::from_rgb(125, 48, 53)
        } else {
            Color32::from_rgb(38, 45, 56)
        };
        ui.painter()
            .rect_filled(rect.shrink(1.0), egui::Rounding::same(5.0), fill);
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(14.0),
        Color32::from_rgb(204, 213, 226),
    );
    response
}
