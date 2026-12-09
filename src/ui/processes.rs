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
    ui,
};
use eframe::egui::{self, Color32, RichText};
#[path = "Procssing/dialogs.rs"]
mod dialogs;
#[path = "Procssing/filter.rs"]
mod filter;
#[path = "Procssing/icons.rs"]
mod icons;
#[path = "Procssing/procfs.rs"]
mod procfs;

use std::{collections::HashMap, path::PathBuf};

pub struct ProcessPageState {
    query: String,
    sort: filter::ProcessSort,
    selected_pid: Option<u32>,
    dialog: Option<dialogs::ProcessDialog>,
    icon_paths: HashMap<(u32, u64), Option<PathBuf>>,
    icon_textures: HashMap<(u32, u64), Option<egui::TextureHandle>>,
}

impl Default for ProcessPageState {
    fn default() -> Self {
        Self {
            query: String::new(),
            sort: filter::ProcessSort::Cpu,
            selected_pid: None,
            dialog: None,
            icon_paths: HashMap::new(),
            icon_textures: HashMap::new(),
        }
    }
}

pub fn show(ui: &mut egui::Ui, monitor: &mut Monitor, state: &mut ProcessPageState) {
    let all_processes = monitor.processes();
    let mut pending_dialog = None;

    ui::section(ui, "Running processes", |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Filter").strong());
            let input_width = (ui.available_width() - 150.0).clamp(180.0, 420.0);
            ui.add(
                egui::TextEdit::singleline(&mut state.query)
                    .hint_text("Name, PID, executable or command")
                    .desired_width(input_width)
                    .margin(egui::Margin::symmetric(10.0, 8.0)),
            );
            if ui::action_button(ui, "Clear", false, 70.0, 36.0).clicked() {
                state.query.clear();
            }
        });
        let mut processes: Vec<_> = all_processes
            .iter()
            .filter(|process| filter::process_matches_query(process, &state.query))
            .cloned()
            .collect();
        filter::sort_processes(&mut processes, state.sort);
        if !processes
            .iter()
            .any(|process| Some(process.pid) == state.selected_pid)
        {
            state.selected_pid = None;
        }
        let selected_process = processes
            .iter()
            .find(|process| Some(process.pid) == state.selected_pid)
            .cloned();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{} matching processes", processes.len()))
                    .size(11.0)
                    .color(Color32::from_rgb(140, 151, 170)),
            );
            ui.label(
                RichText::new(format!(
                    "CPU normalized across {} logical CPUs",
                    monitor.system.cpus().len()
                ))
                .size(10.0)
                .color(Color32::from_rgb(119, 133, 153)),
            );
        });

        ui.add_space(10.0);
        pending_dialog = dialogs::process_actions(ui, selected_process.as_ref());
        ui.add_space(8.0);
        if processes.is_empty() {
            ui.label("No processes match this search.");
            return;
        }

        egui::ScrollArea::horizontal()
            .id_salt("processes_horizontal")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width().max(900.0));
                ui.horizontal(|ui| {
                    header(ui, "PID", 70.0);
                    sort_header(
                        ui,
                        "PROCESS",
                        filter::ProcessSort::Name,
                        &mut state.sort,
                        250.0,
                    );
                    sort_header(ui, "CPU", filter::ProcessSort::Cpu, &mut state.sort, 90.0);
                    sort_header(
                        ui,
                        "MEMORY",
                        filter::ProcessSort::Memory,
                        &mut state.sort,
                        130.0,
                    );
                    header(ui, "DISK READ", 145.0);
                    header(ui, "DISK WRITE", 145.0);
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt("processes_vertical")
                    .max_height(570.0)
                    .auto_shrink([false, false])
                    .show_rows(ui, 34.0, processes.len(), |ui, rows| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for row in rows {
                            let process = &processes[row];
                            if process_row(
                                ui,
                                process,
                                row,
                                Some(process.pid) == state.selected_pid,
                                state,
                            ) {
                                state.selected_pid = Some(process.pid);
                            }
                        }
                    });
            });
    });

    if let Some(dialog) = pending_dialog {
        state.dialog = Some(dialog);
    }
    dialogs::render_dialog(ui.ctx(), monitor, &mut state.dialog);
}

pub fn application_display_name(process: &ProcessRow) -> Option<String> {
    icons::application_display_name(process)
}

pub fn is_main_application_process(process: &ProcessRow) -> bool {
    icons::is_main_application_process(process)
}

pub fn draw_history_icon(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    process: &ProcessRow,
    state: &mut ProcessPageState,
) {
    icons::process_icon(
        ui,
        ctx,
        process,
        &mut state.icon_paths,
        &mut state.icon_textures,
        48.0,
    );
}

fn header(ui: &mut egui::Ui, text: &str, width: f32) {
    ui.add_sized(
        [width, 34.0],
        egui::Label::new(
            RichText::new(text)
                .size(10.0)
                .strong()
                .color(Color32::from_rgb(132, 145, 164)),
        ),
    );
}

fn sort_header(
    ui: &mut egui::Ui,
    text: &str,
    column: filter::ProcessSort,
    sort: &mut filter::ProcessSort,
    width: f32,
) {
    let active = *sort == column;
    let label = if active {
        let direction = if column == filter::ProcessSort::Name {
            " ^"
        } else {
            " v"
        };
        format!("{text}{direction}")
    } else {
        text.to_owned()
    };
    if ui
        .add_sized(
            [width, 34.0],
            egui::Button::new(RichText::new(label).size(10.0).strong().color(if active {
                Color32::from_rgb(190, 211, 241)
            } else {
                Color32::from_rgb(132, 145, 164)
            }))
            .frame(false),
        )
        .clicked()
    {
        *sort = column;
    }
}

fn process_row(
    ui: &mut egui::Ui,
    process: &ProcessRow,
    index: usize,
    selected: bool,
    state: &mut ProcessPageState,
) -> bool {
    let row_fill = if selected {
        Color32::from_rgb(35, 48, 67)
    } else if index.is_multiple_of(2) {
        Color32::from_rgb(25, 30, 39)
    } else {
        Color32::from_rgb(21, 25, 33)
    };
    let response = egui::Frame::default()
        .fill(row_fill)
        .rounding(egui::Rounding::same(5.0))
        .inner_margin(egui::Margin::symmetric(7.0, 3.0))
        .show(ui, |ui| {
            let ctx = ui.ctx().clone();
            ui.horizontal(|ui| {
                let display_name = icons::application_display_name(process)
                    .unwrap_or_else(|| process.name.clone());
                ui.add_sized(
                    [63.0, 28.0],
                    egui::Label::new(
                        RichText::new(process.pid.to_string())
                            .size(11.0)
                            .color(Color32::from_rgb(140, 151, 170)),
                    ),
                );
                icons::process_icon(
                    ui,
                    &ctx,
                    process,
                    &mut state.icon_paths,
                    &mut state.icon_textures,
                    28.0,
                );
                ui.add_sized(
                    [220.0, 28.0],
                    egui::Label::new(
                        RichText::new(display_name)
                            .size(12.0)
                            .color(Color32::from_rgb(224, 229, 238)),
                    )
                    .truncate(),
                );
                ui.add_sized(
                    [90.0, 28.0],
                    egui::Label::new(format!("{:.1}%", process.cpu)),
                );
                ui.add_sized([130.0, 28.0], egui::Label::new(ui::bytes(process.memory)));
                ui.add_sized(
                    [145.0, 28.0],
                    egui::Label::new(format_io_rate(process.read_bytes_per_second)),
                );
                ui.add_sized(
                    [145.0, 28.0],
                    egui::Label::new(format_io_rate(process.written_bytes_per_second)),
                );
            });
        })
        .response;
    ui.interact(
        response.rect,
        ui.make_persistent_id(("process_row", process.pid)),
        egui::Sense::click(),
    )
    .clicked()
}

fn format_io_rate(bytes_per_second: f64) -> String {
    if bytes_per_second <= 0.0 {
        "—".to_owned()
    } else {
        ui::rate(bytes_per_second)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_process_io_is_displayed_as_idle() {
        assert_eq!(format_io_rate(0.0), "—");
        assert_eq!(format_io_rate(1024.0), "1 KiB/s");
    }
}
