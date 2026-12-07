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

use crate::{
    monitor::Monitor,
    ui::{self, charts},
};
use eframe::egui::{self, Color32, RichText};

pub fn show(ui: &mut egui::Ui, monitor: &mut Monitor) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} samples", monitor.history.len()))
                .size(11.0)
                .color(Color32::from_rgb(140, 151, 170)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui::action_button(ui, "Clear history", false, 150.0, 40.0).clicked() {
                monitor.history.clear();
            }
        });
    });
    ui.add_space(12.0);

    ui::section(ui, "CPU, memory and GPU", |ui| {
        charts::resources(ui, &monitor.history, 330.0, "history_resources");
    });
    ui.add_space(14.0);
    ui::section(ui, "Network throughput", |ui| {
        charts::network(ui, &monitor.history, 300.0, "history_network");
    });
}
