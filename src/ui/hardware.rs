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

pub fn show(ui: &mut egui::Ui, monitor: &Monitor) {
    ui.columns(2, |columns| {
        ui::section(&mut columns[0], "Processor", |ui| {
            field(ui, "Model", &monitor.cpu_model);
            field(ui, "Logical CPUs", &monitor.system.cpus().len().to_string());
            field(ui, "Kernel", &monitor.kernel);
            field(ui, "Uptime", &monitor.uptime());
            field(
                ui,
                "Temperature",
                &monitor
                    .cpu_temperature()
                    .map(|temperature| format!("{temperature:.0} °C"))
                    .unwrap_or_else(|| "Unavailable".to_owned()),
            );
            let frequencies = monitor.cpu_frequencies();
            if let Some(frequency) = frequencies.first() {
                field(ui, "Current frequency", &format!("{frequency} MHz"));
            }
        });
        ui::section(&mut columns[1], "Memory", |ui| {
            field(
                ui,
                "Used",
                &format!(
                    "{} / {}",
                    ui::bytes(monitor.system.used_memory()),
                    ui::bytes(monitor.system.total_memory())
                ),
            );
            field(
                ui,
                "Available",
                &ui::bytes(monitor.system.available_memory()),
            );
            field(
                ui,
                "Swap",
                &format!(
                    "{} / {}",
                    ui::bytes(monitor.system.used_swap()),
                    ui::bytes(monitor.system.total_swap())
                ),
            );
        });
    });

    ui.add_space(14.0);
    ui.columns(2, |columns| {
        ui::section(&mut columns[0], "Graphics", |ui| {
            if monitor.gpu.name.is_empty() {
                ui.label("No supported graphics device was detected.");
            } else {
                field(ui, "Device", &monitor.gpu.name);
                field(
                    ui,
                    "Utilization",
                    &monitor
                        .gpu
                        .utilization
                        .map(|value| format!("{value:.0}%"))
                        .unwrap_or_else(|| "Unavailable".to_owned()),
                );
                field(
                    ui,
                    "VRAM",
                    &match (monitor.gpu.memory_used, monitor.gpu.memory_total) {
                        (Some(used), Some(total)) => {
                            format!("{} / {}", ui::bytes(used), ui::bytes(total))
                        }
                        _ => "Unavailable".to_owned(),
                    },
                );
                field(
                    ui,
                    "Temperature",
                    &monitor
                        .gpu
                        .temperature
                        .map(|value| format!("{value:.0} °C"))
                        .unwrap_or_else(|| "Unavailable".to_owned()),
                );
            }
        });
        ui::section(&mut columns[1], "Storage devices", |ui| {
            if monitor.disks.is_empty() {
                ui.label("No mounted filesystems found.");
            }
            for disk in monitor.disks.iter() {
                let total = disk.total_space();
                let available = disk.available_space();
                let used = total.saturating_sub(available);
                let usage = if total > 0 {
                    used as f32 / total as f32
                } else {
                    0.0
                };
                field(
                    ui,
                    &disk.mount_point().display().to_string(),
                    &format!("{} used · {} total", ui::bytes(used), ui::bytes(total)),
                );
                ui.add(
                    egui::ProgressBar::new(usage)
                        .fill(Color32::from_rgb(112, 160, 238))
                        .desired_height(5.0),
                );
                ui.add_space(8.0);
            }
        });
    });

    ui.add_space(14.0);
    ui::section(ui, "Per-core utilization", |ui| {
        ui.columns(2, |columns| {
            for (index, cpu) in monitor.system.cpus().iter().enumerate() {
                let column = index % 2;
                let usage = cpu.cpu_usage();
                columns[column].horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("CPU {index}"))
                            .size(11.0)
                            .color(Color32::from_rgb(180, 190, 205)),
                    );
                    ui.add(
                        egui::ProgressBar::new((usage / 100.0).clamp(0.0, 1.0))
                            .desired_width(180.0)
                            .desired_height(6.0)
                            .fill(Color32::from_rgb(112, 160, 238)),
                    );
                    ui.label(format!("{usage:.0}%"));
                });
            }
        });
    });

    ui.add_space(14.0);
    ui::section(ui, "Resource history", |ui| {
        charts::resources(ui, &monitor.history, 260.0, "hardware_resources");
    });
}

fn field(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .size(11.0)
                .color(Color32::from_rgb(136, 149, 168)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .size(11.0)
                    .color(Color32::from_rgb(224, 229, 238)),
            );
        });
    });
    ui.add_space(6.0);
}
