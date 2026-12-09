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
    monitor::{Monitor, ProcessRow},
    ui::{self, charts},
};
use eframe::egui::{self, Color32, RichText};
use std::collections::HashSet;

#[derive(Default)]
pub struct HistoryPageState {
    applications: Vec<ApplicationActivity>,
    process_icons: ui::processes::ProcessPageState,
}

struct ApplicationActivity {
    name: String,
    process: ProcessRow,
    running: bool,
}

impl HistoryPageState {
    pub fn observe_applications(&mut self, processes: &[ProcessRow]) {
        let mut observed = HashSet::new();
        for process in processes {
            if !ui::processes::is_main_application_process(process) {
                continue;
            }
            let Some(name) = ui::processes::application_display_name(process) else {
                continue;
            };
            let key = (process.pid, process.started_at);
            observed.insert(key);
            if let Some(activity) = self
                .applications
                .iter_mut()
                .find(|activity| (activity.process.pid, activity.process.started_at) == key)
            {
                activity.process = process.clone();
                activity.running = true;
            } else {
                self.applications.push(ApplicationActivity {
                    name,
                    process: process.clone(),
                    running: true,
                });
            }
        }

        for activity in &mut self.applications {
            activity.running =
                observed.contains(&(activity.process.pid, activity.process.started_at));
        }
        if self.applications.len() > 100 {
            self.applications
                .drain(0..self.applications.len().saturating_sub(100));
        }
    }

    fn clear(&mut self) {
        self.applications.clear();
    }
}

pub fn show(ui: &mut egui::Ui, monitor: &mut Monitor, state: &mut HistoryPageState) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} samples", monitor.history.len()))
                .size(11.0)
                .color(Color32::from_rgb(140, 151, 170)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui::action_button(ui, "Clear history", false, 150.0, 40.0).clicked() {
                monitor.history.clear();
                state.clear();
            }
        });
    });
    ui.add_space(12.0);

    ui::section(ui, "Applications used this session", |ui| {
        if state.applications.is_empty() {
            ui.label(
                RichText::new("No desktop applications have been detected yet.")
                    .size(14.0)
                    .color(Color32::from_rgb(170, 181, 198)),
            );
            return;
        }
        ui.label(
            RichText::new("Applications observed while ArchMon has been running.")
                .size(12.0)
                .color(Color32::from_rgb(140, 151, 170)),
        );
        ui.add_space(12.0);

        let HistoryPageState {
            applications,
            process_icons,
        } = state;
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical()
            .id_salt("application_history")
            .max_height(460.0)
            .show(ui, |ui| {
                for (index, activity) in applications.iter().rev().enumerate() {
                    let fill = if index.is_multiple_of(2) {
                        Color32::from_rgb(25, 30, 39)
                    } else {
                        Color32::from_rgb(21, 25, 33)
                    };
                    egui::Frame::default()
                        .fill(fill)
                        .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(39, 45, 56)))
                        .rounding(egui::Rounding::same(8.0))
                        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui::processes::draw_history_icon(
                                    ui,
                                    &ctx,
                                    &activity.process,
                                    process_icons,
                                );
                                ui.add_space(8.0);
                                let details_width = (ui.available_width() - 115.0).max(180.0);
                                ui.allocate_ui_with_layout(
                                    egui::vec2(details_width, 48.0),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.add_sized(
                                            [details_width, 25.0],
                                            egui::Label::new(
                                                RichText::new(&activity.name)
                                                    .size(16.0)
                                                    .strong()
                                                    .color(Color32::from_rgb(232, 236, 243)),
                                            )
                                            .truncate(),
                                        );
                                        ui.add_sized(
                                            [details_width, 20.0],
                                            egui::Label::new(
                                                RichText::new(format!(
                                                    "{}  ·  PID {}",
                                                    activity.process.name, activity.process.pid
                                                ))
                                                .size(11.0)
                                                .color(Color32::from_rgb(140, 151, 170)),
                                            )
                                            .truncate(),
                                        );
                                    },
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let (color, label) = if activity.running {
                                            (Color32::from_rgb(76, 195, 160), "Running")
                                        } else {
                                            (Color32::from_rgb(140, 151, 170), "Closed")
                                        };
                                        ui.add_sized(
                                            [88.0, 30.0],
                                            egui::Label::new(
                                                RichText::new(label)
                                                    .size(13.0)
                                                    .strong()
                                                    .color(color),
                                            )
                                            .halign(egui::Align::Center),
                                        );
                                    },
                                );
                            });
                        });
                }
            });
    });

    ui.add_space(16.0);
    ui::section(ui, "CPU, memory and GPU", |ui| {
        charts::resources(ui, &monitor.history, 330.0, "history_resources");
    });
    ui.add_space(14.0);
    ui::section(ui, "Network throughput", |ui| {
        charts::network(ui, &monitor.history, 300.0, "history_network");
    });
}
