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
use eframe::egui::{self, Color32};

pub fn show(ui: &mut egui::Ui, monitor: &Monitor) {
    let cpu = monitor.system.global_cpu_usage();
    let memory = monitor.memory_percent();
    let memory_detail = format!(
        "{} / {}",
        ui::bytes(monitor.system.used_memory()),
        ui::bytes(monitor.system.total_memory())
    );
    let gpu_value = monitor
        .gpu
        .utilization
        .map(|usage| format!("{usage:.0}%"))
        .unwrap_or_else(|| "—".to_owned());
    let gpu_detail = if monitor.gpu.name.is_empty() {
        "No supported GPU data".to_owned()
    } else {
        monitor.gpu.name.clone()
    };
    let cpu_temp = monitor
        .cpu_temperature()
        .map(|temperature| format!("{temperature:.0} °C"))
        .unwrap_or_else(|| "Unavailable".to_owned());

    ui.columns(4, |columns| {
        ui::metric(
            &mut columns[0],
            "Processor",
            &format!("{cpu:.0}%"),
            &format!("{} logical CPUs", monitor.system.cpus().len()),
            Some(cpu),
            Color32::from_rgb(112, 160, 238),
        );
        ui::metric(
            &mut columns[1],
            "Memory",
            &format!("{memory:.0}%"),
            &memory_detail,
            Some(memory),
            Color32::from_rgb(76, 195, 160),
        );
        ui::metric(
            &mut columns[2],
            "Graphics",
            &gpu_value,
            &gpu_detail,
            monitor.gpu.utilization,
            Color32::from_rgb(231, 173, 91),
        );
        ui::metric(
            &mut columns[3],
            "CPU temperature",
            &cpu_temp,
            &monitor.cpu_model,
            None,
            Color32::from_rgb(220, 126, 128),
        );
    });

    ui.add_space(16.0);
    ui::section(ui, "Resource history", |ui| {
        charts::resources(ui, &monitor.history, 285.0, "overview_resources");
    });

    ui.add_space(14.0);
    ui.columns(2, |columns| {
        ui::section(&mut columns[0], "Network", |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("↓ {}", ui::rate(monitor.network_rx)))
                        .size(12.0)
                        .color(Color32::from_rgb(76, 195, 160)),
                );
                ui.add_space(14.0);
                ui.label(
                    egui::RichText::new(format!("↑ {}", ui::rate(monitor.network_tx)))
                        .size(12.0)
                        .color(Color32::from_rgb(172, 137, 235)),
                );
            });
            ui.add_space(6.0);
            charts::network(ui, &monitor.history, 190.0, "overview_network");
        });
        ui::section(&mut columns[1], "Storage", |ui| {
            if monitor.disks.is_empty() {
                ui.label("No mounted filesystems found.");
            }
            for disk in monitor.disks.iter() {
                let total = disk.total_space();
                let used = total.saturating_sub(disk.available_space());
                let usage = if total > 0 {
                    used as f32 / total as f32
                } else {
                    0.0
                };
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(disk.mount_point().display().to_string())
                            .strong()
                            .size(12.0),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(format!("{:.0}%", usage * 100.0))
                    });
                });
                ui.add(
                    egui::ProgressBar::new(usage)
                        .fill(Color32::from_rgb(112, 160, 238))
                        .desired_height(5.0),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "{} used of {}",
                        ui::bytes(used),
                        ui::bytes(total)
                    ))
                    .size(10.0)
                    .color(Color32::from_rgb(140, 151, 170)),
                );
                ui.add_space(8.0);
            }
        });
    });
}
