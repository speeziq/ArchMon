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

use crate::ui;
use eframe::egui::{self, Color32, RichText};

pub fn show(ui: &mut egui::Ui) {
    ui::section(ui, "ArchMon", |ui| {
        detail(ui, "Developer", "Speeziq");
        ui.horizontal(|ui| {
            label(ui, "GitHub");
            ui.hyperlink_to("github.com/speeziq", "https://github.com/speeziq");
        });
        detail(ui, "Discord username", "speeziq");
        detail(ui, "Version", env!("CARGO_PKG_VERSION"));
    });

    ui.add_space(14.0);
    ui::section(ui, "About this application", |ui| {
        ui.label(
            RichText::new(
                "A focused system monitor for Arch Linux. It brings live hardware readings, process activity, and resource history together in one desktop dashboard.",
            )
            .size(13.0)
            .color(Color32::from_rgb(190, 199, 212)),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new(
                "System information is collected locally from Linux interfaces and available hardware drivers.",
            )
            .size(11.0)
            .color(Color32::from_rgb(136, 149, 168)),
        );
    });
}

fn detail(ui: &mut egui::Ui, key: &str, value: &str) {
    ui.horizontal(|ui| {
        label(ui, key);
        ui.label(
            RichText::new(value)
                .size(13.0)
                .color(Color32::from_rgb(232, 236, 243)),
        );
    });
}

fn label(ui: &mut egui::Ui, value: &str) {
    ui.add_sized(
        [150.0, 28.0],
        egui::Label::new(
            RichText::new(value)
                .size(12.0)
                .color(Color32::from_rgb(136, 149, 168)),
        ),
    );
}
