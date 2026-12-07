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
    ui::{self},
};
use eframe::egui::{self, RichText};
use std::{fs, path::Path};

pub fn show(ui: &mut egui::Ui, monitor: &Monitor) {
    ui.columns(2, |columns| {
        ui::section(&mut columns[0], "Operating system", |ui| {
            field(ui, "Distribution", &Monitor::os_name());
            field(ui, "Kernel", &monitor.kernel);
            field(ui, "Architecture", std::env::consts::ARCH);
            field(ui, "Hostname", &Monitor::host_name());
            field(ui, "Desktop", &env_value("XDG_CURRENT_DESKTOP"));
            field(ui, "Session", &env_value("XDG_SESSION_TYPE"));
            field(ui, "Uptime", &monitor.uptime());
        });
        ui::section(&mut columns[1], "Machine", |ui| {
            field(
                ui,
                "Manufacturer",
                &read_system_file("/sys/class/dmi/id/sys_vendor"),
            );
            field(
                ui,
                "Product",
                &read_system_file("/sys/class/dmi/id/product_name"),
            );
            field(ui, "Processor", &monitor.cpu_model);
            field(ui, "Physical cores", &monitor.physical_core_count());
            field(ui, "Logical CPUs", &monitor.system.cpus().len().to_string());
        });
    });

    ui.add_space(14.0);
    ui.columns(2, |columns| {
        ui::section(&mut columns[0], "Memory", |ui| {
            field(
                ui,
                "RAM used",
                &format!(
                    "{} / {}",
                    ui::bytes(monitor.system.used_memory()),
                    ui::bytes(monitor.system.total_memory())
                ),
            );
            field(
                ui,
                "RAM available",
                &ui::bytes(monitor.system.available_memory()),
            );
            field(
                ui,
                "Swap used",
                &format!(
                    "{} / {}",
                    ui::bytes(monitor.system.used_swap()),
                    ui::bytes(monitor.system.total_swap())
                ),
            );
        });
        ui::section(&mut columns[1], "Graphics", |ui| {
            field(
                ui,
                "GPU",
                if monitor.gpu.name.is_empty() {
                    "Not detected"
                } else {
                    &monitor.gpu.name
                },
            );
            field(
                ui,
                "GPU utilization",
                &monitor
                    .gpu
                    .utilization
                    .map(|usage| format!("{usage:.1}%"))
                    .unwrap_or_else(|| "Unavailable".to_owned()),
            );
            field(
                ui,
                "GPU temperature",
                &monitor
                    .gpu
                    .temperature
                    .map(|temperature| format!("{temperature:.0} °C"))
                    .unwrap_or_else(|| "Unavailable".to_owned()),
            );
        });
    });

    ui.add_space(14.0);
    ui::section(ui, "Network interfaces", |ui| {
        let mut interfaces: Vec<_> = monitor.networks.iter().collect();
        interfaces.sort_by_key(|(name, _)| *name);
        if interfaces.is_empty() {
            ui.label("No network interfaces found.");
        }
        for (name, data) in interfaces {
            ui.horizontal(|ui| {
                ui.label(RichText::new(name).strong().size(12.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "↓ {}   ↑ {}",
                            ui::bytes(data.total_received()),
                            ui::bytes(data.total_transmitted())
                        ))
                        .size(11.0)
                        .color(egui::Color32::from_rgb(146, 158, 177)),
                    );
                });
            });
        }
    });
}

fn field(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .size(11.0)
                .color(egui::Color32::from_rgb(136, 149, 168)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value).size(11.0));
        });
    });
    ui.add_space(5.0);
}

fn env_value(key: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| "Unavailable".to_owned())
}

fn read_system_file(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path)
        .map(|value| value.trim().to_owned())
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Unavailable".to_owned())
}
