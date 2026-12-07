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
use std::{
    cmp::Reverse,
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProcessSort {
    Cpu,
    Memory,
    Name,
}

pub struct ProcessPageState {
    query: String,
    sort: ProcessSort,
    selected_pid: Option<u32>,
    dialog: Option<ProcessDialog>,
}

impl Default for ProcessPageState {
    fn default() -> Self {
        Self {
            query: String::new(),
            sort: ProcessSort::Cpu,
            selected_pid: None,
            dialog: None,
        }
    }
}

enum ProcessDialog {
    ConfirmKill(ProcessRow),
    Properties(ProcessRow),
    MemoryMap {
        pid: u32,
        name: String,
        query: String,
        result: Result<Vec<MemoryRegion>, String>,
    },
    OpenFiles {
        pid: u32,
        name: String,
        result: Result<Vec<OpenFileEntry>, String>,
    },
    Message {
        title: String,
        text: String,
    },
}

struct MemoryRegion {
    range: String,
    permissions: String,
    offset: String,
    device: String,
    inode: String,
    size_bytes: u64,
    path: Option<PathBuf>,
    label: String,
}

struct OpenFileEntry {
    descriptor: String,
    target: String,
    kind: &'static str,
    path: Option<PathBuf>,
}

pub fn show(ui: &mut egui::Ui, monitor: &Monitor, state: &mut ProcessPageState) {
    let mut processes = monitor.processes();
    let normalized_query = state.query.trim().to_lowercase();
    processes.retain(|process| {
        normalized_query.is_empty() || process.name.to_lowercase().contains(&normalized_query)
    });
    sort_processes(&mut processes, state.sort);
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
    let mut pending_dialog = None;

    ui::section(ui, "Running processes", |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Filter").strong());
            let input_width = (ui.available_width() - 150.0).clamp(180.0, 420.0);
            ui.add(
                egui::TextEdit::singleline(&mut state.query)
                    .hint_text("Search process name")
                    .desired_width(input_width)
                    .margin(egui::Margin::symmetric(10.0, 8.0)),
            );
        });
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
        pending_dialog = process_actions(ui, selected_process.as_ref());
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
                    sort_header(ui, "PROCESS", ProcessSort::Name, &mut state.sort, 250.0);
                    sort_header(ui, "CPU", ProcessSort::Cpu, &mut state.sort, 90.0);
                    sort_header(ui, "MEMORY", ProcessSort::Memory, &mut state.sort, 130.0);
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
    render_dialog(ui.ctx(), monitor, &mut state.dialog);
}

fn process_actions(ui: &mut egui::Ui, selected: Option<&ProcessRow>) -> Option<ProcessDialog> {
    let enabled = selected.is_some();
    let button_width = ((ui.available_width() - 36.0) / 4.0).clamp(112.0, 160.0);
    let mut action = None;
    ui.horizontal(|ui| {
        for (label, dialog) in [
            ("Kill process", 0),
            ("Memory map", 1),
            ("Properties", 2),
            ("Open files", 3),
        ] {
            let response = ui.add_enabled_ui(enabled, |ui| {
                ui::action_button(
                    ui,
                    label,
                    false,
                    button_width.min(ui.available_width()),
                    38.0,
                )
            });
            if response.inner.clicked() {
                action = selected.map(|process| match dialog {
                    0 => ProcessDialog::ConfirmKill(process.clone()),
                    1 => ProcessDialog::MemoryMap {
                        pid: process.pid,
                        name: process.name.clone(),
                        query: String::new(),
                        result: read_memory_map(process.pid),
                    },
                    2 => ProcessDialog::Properties(process.clone()),
                    _ => ProcessDialog::OpenFiles {
                        pid: process.pid,
                        name: process.name.clone(),
                        result: read_open_files(process.pid),
                    },
                });
            }
        }
    });
    action
}

fn sort_processes(processes: &mut [ProcessRow], sort: ProcessSort) {
    match sort {
        ProcessSort::Cpu => processes.sort_by(|a, b| b.cpu.total_cmp(&a.cpu)),
        ProcessSort::Memory => processes.sort_by_key(|process| Reverse(process.memory)),
        ProcessSort::Name => processes.sort_by_key(|process| process.name.to_lowercase()),
    }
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
    column: ProcessSort,
    sort: &mut ProcessSort,
    width: f32,
) {
    let active = *sort == column;
    let label = if active {
        let direction = if column == ProcessSort::Name {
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

fn process_row(ui: &mut egui::Ui, process: &ProcessRow, index: usize, selected: bool) -> bool {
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
            ui.horizontal(|ui| {
                ui.add_sized(
                    [63.0, 28.0],
                    egui::Label::new(
                        RichText::new(process.pid.to_string())
                            .size(11.0)
                            .color(Color32::from_rgb(140, 151, 170)),
                    ),
                );
                ui.add_sized(
                    [250.0, 28.0],
                    egui::Label::new(
                        RichText::new(&process.name)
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

fn render_dialog(ctx: &egui::Context, monitor: &Monitor, dialog: &mut Option<ProcessDialog>) {
    let Some(current) = dialog.take() else {
        return;
    };
    match current {
        ProcessDialog::ConfirmKill(process) => {
            let mut open = true;
            let mut confirm = false;
            let mut close_requested = false;
            egui::Window::new("Terminate process?")
                .collapsible(false)
                .resizable(false)
                .frame(dialog_frame())
                .open(&mut open)
                .show(ctx, |ui| {
                    style_dialog_text(ui);
                    ui.label(format!(
                        "Send SIGTERM to {} (PID {})?",
                        process.name, process.pid
                    ));
                    ui.label("The process may save its state and exit gracefully.");
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui::action_button(ui, "Send SIGTERM", false, 130.0, 36.0).clicked() {
                            confirm = true;
                        }
                        if ui::action_button(ui, "Cancel", false, 90.0, 36.0).clicked() {
                            close_requested = true;
                        }
                    });
                });
            if close_requested {
                open = false;
            }
            if confirm {
                let result = monitor.terminate_process(&process);
                *dialog = Some(ProcessDialog::Message {
                    title: if result.is_ok() {
                        "Signal sent".to_owned()
                    } else {
                        "Could not terminate process".to_owned()
                    },
                    text: result
                        .err()
                        .unwrap_or_else(|| format!("SIGTERM sent to {}.", process.name)),
                });
            } else if open {
                *dialog = Some(ProcessDialog::ConfirmKill(process));
            }
        }
        ProcessDialog::Properties(process) => {
            let mut open = true;
            egui::Window::new(format!("Properties — {}", process.name))
                .collapsible(false)
                .resizable(true)
                .default_size([620.0, 420.0])
                .frame(dialog_frame())
                .open(&mut open)
                .show(ctx, |ui| {
                    style_dialog_text(ui);
                    ui.set_min_width(500.0);
                    property(ui, "Name", &process.name);
                    property(ui, "Process ID", &process.pid.to_string());
                    property(ui, "State", &process.status);
                    property(ui, "CPU", &format!("{:.1}%", process.cpu));
                    property(ui, "Resident memory", &ui::bytes(process.memory));
                    property(ui, "Virtual memory", &ui::bytes(process.virtual_memory));
                    property(ui, "Executable", &process.executable);
                    ui.label(RichText::new("Command").strong());
                    ui.add(
                        egui::Label::new(RichText::new(&process.command).monospace().size(11.0))
                            .wrap(),
                    );
                });
            if open {
                *dialog = Some(ProcessDialog::Properties(process));
            }
        }
        ProcessDialog::MemoryMap {
            pid,
            name,
            mut query,
            result,
        } => {
            let mut open = true;
            let mut open_location = None;
            let mut location_error = None;
            egui::Window::new(format!("Memory map · {name} ({pid})"))
                .collapsible(false)
                .resizable(true)
                .default_size([900.0, 620.0])
                .frame(dialog_frame())
                .open(&mut open)
                .show(ctx, |ui| {
                    style_dialog_text(ui);
                    match &result {
                        Ok(regions) => {
                            let filter = query.to_lowercase();
                            let filtered: Vec<_> = regions
                                .iter()
                                .filter(|region| {
                                    query.is_empty()
                                        || region.label.to_lowercase().contains(&filter)
                                        || region.range.contains(&query)
                                        || region.permissions.contains(&query)
                                })
                                .collect();
                            ui.horizontal(|ui| {
                                ui.colored_label(
                                    Color32::from_rgb(110, 195, 160),
                                    format!(
                                        "{} mappings{}",
                                        regions.len(),
                                        if regions.len() == 500 { " (limit)" } else { "" }
                                    ),
                                );
                                ui.colored_label(
                                    Color32::from_rgb(130, 176, 230),
                                    format!(
                                        "{} mapped",
                                        ui::bytes(
                                            regions.iter().map(|region| region.size_bytes).sum()
                                        )
                                    ),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut query)
                                                .hint_text("Filter regions")
                                                .desired_width(210.0),
                                        );
                                    },
                                );
                            });
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                map_header(ui, "SIZE", 86.0);
                                map_header(ui, "PERMISSIONS", 104.0);
                                map_header(ui, "ADDRESS RANGE", 190.0);
                                map_header(ui, "MAPPING", 360.0);
                                map_header(ui, "", 100.0);
                            });
                            egui::ScrollArea::vertical()
                                .max_height(480.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for (index, region) in filtered.iter().enumerate() {
                                        let fill = if index.is_multiple_of(2) {
                                            Color32::from_rgb(27, 34, 45)
                                        } else {
                                            Color32::from_rgb(22, 28, 38)
                                        };
                                        egui::Frame::default()
                                            .fill(fill)
                                            .rounding(egui::Rounding::same(5.0))
                                            .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.add_sized(
                                                        [78.0, 30.0],
                                                        egui::Label::new(
                                                            RichText::new(ui::bytes(
                                                                region.size_bytes,
                                                            ))
                                                            .color(Color32::from_rgb(
                                                                130, 176, 230,
                                                            )),
                                                        ),
                                                    );
                                                    ui.add_sized(
                                                        [96.0, 30.0],
                                                        egui::Label::new(
                                                            RichText::new(&region.permissions)
                                                                .monospace()
                                                                .color(permission_color(
                                                                    &region.permissions,
                                                                )),
                                                        ),
                                                    );
                                                    let address_tip = format!(
                                                        "Offset: {} · Device: {} · Inode: {}",
                                                        region.offset, region.device, region.inode
                                                    );
                                                    ui.add_sized(
                                                        [182.0, 30.0],
                                                        egui::Label::new(
                                                            RichText::new(&region.range)
                                                                .monospace()
                                                                .size(10.0)
                                                                .color(Color32::from_rgb(
                                                                    174, 190, 211,
                                                                )),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(address_tip);
                                                    let mapping_width =
                                                        (ui.available_width() - 112.0).max(100.0);
                                                    let label = if region.label.is_empty() {
                                                        "[anonymous]"
                                                    } else {
                                                        &region.label
                                                    };
                                                    ui.add_sized(
                                                        [mapping_width, 30.0],
                                                        egui::Label::new(
                                                            RichText::new(label)
                                                                .monospace()
                                                                .size(10.0)
                                                                .color(Color32::from_rgb(
                                                                    220, 228, 240,
                                                                )),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(&region.label);
                                                    if let Some(path) = &region.path {
                                                        if ui::action_button(
                                                            ui,
                                                            "Open folder",
                                                            false,
                                                            100.0,
                                                            30.0,
                                                        )
                                                        .clicked()
                                                        {
                                                            open_location = Some(path.clone());
                                                        }
                                                    } else {
                                                        ui.add_sized(
                                                            [100.0, 30.0],
                                                            egui::Label::new(
                                                                RichText::new("—").color(
                                                                    Color32::from_rgb(
                                                                        114, 132, 154,
                                                                    ),
                                                                ),
                                                            ),
                                                        );
                                                    }
                                                });
                                            });
                                    }
                                    if filtered.is_empty() {
                                        ui.colored_label(
                                            Color32::from_rgb(170, 185, 204),
                                            "No memory regions match this filter.",
                                        );
                                    }
                                });
                        }
                        Err(error) => {
                            ui.colored_label(Color32::from_rgb(245, 137, 137), error);
                        }
                    }
                });
            if open {
                *dialog = Some(ProcessDialog::MemoryMap {
                    pid,
                    name,
                    query,
                    result,
                });
            }
            if let Some(path) = open_location {
                location_error = open_in_file_manager(&path).err();
            }
            if let Some(error) = location_error {
                *dialog = Some(ProcessDialog::Message {
                    title: "Could not open location".to_owned(),
                    text: error,
                });
            }
        }
        ProcessDialog::OpenFiles { pid, name, result } => {
            let mut open = true;
            let mut open_location = None;
            let mut location_error = None;
            egui::Window::new(format!("Open files · {name} ({pid})"))
                .collapsible(false)
                .resizable(true)
                .default_size([850.0, 590.0])
                .frame(dialog_frame())
                .open(&mut open)
                .show(ctx, |ui| {
                    style_dialog_text(ui);
                    match &result {
                        Ok(files) => {
                            let file_count =
                                files.iter().filter(|file| file.path.is_some()).count();
                            ui.horizontal(|ui| {
                                ui.colored_label(
                                    Color32::from_rgb(110, 195, 160),
                                    format!("{} descriptors", files.len()),
                                );
                                ui.colored_label(
                                    Color32::from_rgb(130, 176, 230),
                                    format!("{file_count} filesystem paths"),
                                );
                            });
                            ui.label(
                                RichText::new(
                                    "Select Open folder to reveal a path. Sockets and anonymous descriptors have no file location.",
                                )
                                .size(11.0)
                                .color(Color32::from_rgb(160, 177, 199)),
                            );
                            ui.add_space(10.0);
                            if files.is_empty() {
                                ui.colored_label(
                                    Color32::from_rgb(180, 196, 216),
                                    "No open file descriptors were found.",
                                );
                            }
                            egui::ScrollArea::vertical()
                                .max_height(440.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for (index, file) in files.iter().enumerate() {
                                        let fill = if index.is_multiple_of(2) {
                                            Color32::from_rgb(27, 34, 45)
                                        } else {
                                            Color32::from_rgb(22, 28, 38)
                                        };
                                        egui::Frame::default()
                                            .fill(fill)
                                            .rounding(egui::Rounding::same(5.0))
                                            .inner_margin(egui::Margin::symmetric(9.0, 4.0))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.colored_label(
                                                        file_kind_color(file.kind),
                                                        format!("FD {}", file.descriptor),
                                                    );
                                                    ui.add_sized(
                                                        [60.0, 30.0],
                                                        egui::Label::new(
                                                            RichText::new(file.kind)
                                                                .color(file_kind_color(file.kind)),
                                                        ),
                                                    );
                                                    let target_width =
                                                        (ui.available_width() - 125.0).max(100.0);
                                                    ui.add_sized(
                                                        [target_width, 30.0],
                                                        egui::Label::new(
                                                            RichText::new(&file.target)
                                                                .monospace()
                                                                .size(11.0)
                                                                .color(Color32::from_rgb(
                                                                    224, 232, 244,
                                                                )),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(&file.target);
                                                    if let Some(path) = &file.path {
                                                        if ui::action_button(
                                                            ui,
                                                            "Open folder",
                                                            false,
                                                            112.0,
                                                            30.0,
                                                        )
                                                        .clicked()
                                                        {
                                                            open_location = Some(path.clone());
                                                        }
                                                    } else {
                                                        ui.add_sized(
                                                            [112.0, 30.0],
                                                            egui::Label::new(
                                                                RichText::new("No location")
                                                                    .size(10.0)
                                                                    .color(Color32::from_rgb(
                                                                        120, 139, 162,
                                                                    )),
                                                            ),
                                                        );
                                                    }
                                                });
                                            });
                                    }
                                });
                        }
                        Err(error) => {
                            ui.colored_label(Color32::from_rgb(245, 137, 137), error);
                        }
                    }
                });
            if open {
                *dialog = Some(ProcessDialog::OpenFiles { pid, name, result });
            }
            if let Some(path) = open_location {
                location_error = open_in_file_manager(&path).err();
            }
            if let Some(error) = location_error {
                *dialog = Some(ProcessDialog::Message {
                    title: "Could not open location".to_owned(),
                    text: error,
                });
            }
        }
        ProcessDialog::Message { title, text } => {
            let mut open = true;
            let mut close_requested = false;
            egui::Window::new(&title)
                .collapsible(false)
                .resizable(false)
                .frame(dialog_frame())
                .open(&mut open)
                .show(ctx, |ui| {
                    style_dialog_text(ui);
                    ui.label(&text);
                    if ui::action_button(ui, "Close", false, 90.0, 36.0).clicked() {
                        close_requested = true;
                    }
                });
            if close_requested {
                open = false;
            }
            if open {
                *dialog = Some(ProcessDialog::Message { title, text });
            }
        }
    }
}

fn property(ui: &mut egui::Ui, name: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [145.0, 26.0],
            egui::Label::new(
                RichText::new(name)
                    .color(Color32::from_rgb(139, 151, 170))
                    .size(11.0),
            ),
        );
        ui.label(RichText::new(value).size(11.0));
    });
}

fn dialog_frame() -> egui::Frame {
    egui::Frame::default()
        .fill(Color32::from_rgb(19, 25, 34))
        .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(58, 76, 101)))
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::same(16.0))
}

fn style_dialog_text(ui: &mut egui::Ui) {
    ui.visuals_mut().override_text_color = Some(Color32::from_rgb(224, 232, 244));
}

fn map_header(ui: &mut egui::Ui, title: &str, width: f32) {
    ui.add_sized(
        [width, 25.0],
        egui::Label::new(
            RichText::new(title)
                .strong()
                .size(10.0)
                .color(Color32::from_rgb(135, 157, 186)),
        ),
    );
}

fn permission_color(permissions: &str) -> Color32 {
    if permissions.starts_with("rwx") {
        Color32::from_rgb(132, 208, 159)
    } else if permissions.starts_with("r-x") {
        Color32::from_rgb(122, 190, 228)
    } else {
        Color32::from_rgb(190, 175, 130)
    }
}

fn file_kind_color(kind: &str) -> Color32 {
    match kind {
        "FILE" => Color32::from_rgb(123, 190, 233),
        "DEVICE" => Color32::from_rgb(186, 157, 235),
        "SOCKET" => Color32::from_rgb(232, 177, 108),
        "PIPE" => Color32::from_rgb(115, 202, 166),
        "ANON" => Color32::from_rgb(164, 174, 193),
        _ => Color32::from_rgb(153, 165, 184),
    }
}

fn classify_open_file(target: &str) -> (&'static str, Option<PathBuf>) {
    if let Some(path) = path_from_target(target) {
        return (
            if target.starts_with("/dev/") {
                "DEVICE"
            } else {
                "FILE"
            },
            Some(path),
        );
    }
    let kind = if target.starts_with("socket:[") {
        "SOCKET"
    } else if target.starts_with("pipe:[") {
        "PIPE"
    } else if target.starts_with("anon_inode:[")
        || target.starts_with("/anon_inode:")
        || target.starts_with("/dmabuf:")
        || target.starts_with("/memfd:")
    {
        "ANON"
    } else {
        "OTHER"
    };
    (kind, None)
}

fn open_in_file_manager(target: &Path) -> Result<PathBuf, String> {
    let location = if target.is_dir() {
        target.to_path_buf()
    } else {
        target
            .parent()
            .ok_or_else(|| format!("{} has no parent directory.", target.display()))?
            .to_path_buf()
    };
    if !location.is_absolute() {
        return Err(format!("{} is not an absolute path.", location.display()));
    }
    if !location.is_dir() {
        return Err(format!(
            "The containing directory {} is no longer available.",
            location.display()
        ));
    }
    Command::new("xdg-open")
        .arg(&location)
        .spawn()
        .map_err(|error| {
            format!(
                "Could not launch the file manager for {}: {error}. Ensure xdg-utils is installed.",
                location.display()
            )
        })?;
    Ok(location)
}

fn path_from_target(target: &str) -> Option<PathBuf> {
    let path = target.strip_suffix(" (deleted)").unwrap_or(target);
    if !path.starts_with('/')
        || path.starts_with("/memfd:")
        || path.starts_with("/anon_inode:")
        || path.starts_with("/dmabuf:")
    {
        return None;
    }
    Some(PathBuf::from(path))
}

fn read_memory_map(pid: u32) -> Result<Vec<MemoryRegion>, String> {
    let path = PathBuf::from(format!("/proc/{pid}/maps"));
    let file = fs::File::open(&path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    let mut lines = BufReader::new(file).lines();
    let mut regions = Vec::new();
    for line in lines.by_ref().take(501) {
        let line = line.map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        regions.push(parse_memory_region(&line)?);
    }
    if regions.len() > 500 {
        regions.truncate(500);
    }
    Ok(regions)
}

fn parse_memory_region(line: &str) -> Result<MemoryRegion, String> {
    let mut fields = line.split_whitespace();
    let range = fields
        .next()
        .ok_or_else(|| format!("Invalid memory map entry: {line}"))?;
    let permissions = fields
        .next()
        .ok_or_else(|| format!("Invalid memory map entry: {line}"))?;
    let offset = fields
        .next()
        .ok_or_else(|| format!("Invalid memory map entry: {line}"))?;
    let device = fields
        .next()
        .ok_or_else(|| format!("Invalid memory map entry: {line}"))?;
    let inode = fields
        .next()
        .ok_or_else(|| format!("Invalid memory map entry: {line}"))?;
    let label = fields.collect::<Vec<_>>().join(" ");
    let size_bytes = range
        .split_once('-')
        .and_then(|(start, end)| {
            Some(
                u64::from_str_radix(end, 16)
                    .ok()?
                    .saturating_sub(u64::from_str_radix(start, 16).ok()?),
            )
        })
        .ok_or_else(|| format!("Invalid memory address range: {range}"))?;
    Ok(MemoryRegion {
        range: range.to_owned(),
        permissions: permissions.to_owned(),
        offset: offset.to_owned(),
        device: device.to_owned(),
        inode: inode.to_owned(),
        size_bytes,
        path: path_from_target(&label),
        label,
    })
}

fn read_open_files(pid: u32) -> Result<Vec<OpenFileEntry>, String> {
    let directory = PathBuf::from(format!("/proc/{pid}/fd"));
    let entries = fs::read_dir(&directory)
        .map_err(|error| format!("Could not list {}: {error}", directory.display()))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("Could not read a file descriptor: {error}"))?;
        let descriptor = entry.file_name().to_string_lossy().into_owned();
        let target = fs::read_link(entry.path()).map(|path| path.display().to_string());
        let target = match target {
            Ok(target) => target,
            Err(error) => format!("Unavailable ({error})"),
        };
        let (kind, path) = classify_open_file(&target);
        files.push(OpenFileEntry {
            descriptor,
            target,
            kind,
            path,
        });
    }
    files.sort_by_key(|file| file.descriptor.parse::<u32>().unwrap_or(u32::MAX));
    files.truncate(500);
    Ok(files)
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
    fn memory_sort_places_largest_process_first() {
        let mut processes = vec![
            process_row_for_test(10, "small", 100),
            process_row_for_test(20, "large", 500),
        ];

        sort_processes(&mut processes, ProcessSort::Memory);

        assert_eq!(processes[0].name, "large");
    }

    #[test]
    fn empty_process_io_is_displayed_as_idle() {
        assert_eq!(format_io_rate(0.0), "—");
        assert_eq!(format_io_rate(1024.0), "1 KiB/s");
    }

    #[test]
    fn memory_regions_include_size_and_openable_path() {
        let region =
            parse_memory_region("7f000000-7f001000 r-xp 00001000 08:01 12345 /usr/lib/example.so")
                .unwrap();

        assert_eq!(region.size_bytes, 4096);
        assert_eq!(region.permissions, "r-xp");
        assert_eq!(region.path, Some(PathBuf::from("/usr/lib/example.so")));
    }

    #[test]
    fn pseudo_file_descriptors_do_not_offer_a_folder_location() {
        for (target, kind) in [
            ("socket:[123]", "SOCKET"),
            ("pipe:[123]", "PIPE"),
            ("anon_inode:[pidfd]", "ANON"),
            ("/dmabuf:123", "ANON"),
        ] {
            let (actual_kind, path) = classify_open_file(target);
            assert_eq!(actual_kind, kind);
            assert!(path.is_none());
        }

        let (kind, path) = classify_open_file("/dev/dri/card2");
        assert_eq!(kind, "DEVICE");
        assert_eq!(path, Some(PathBuf::from("/dev/dri/card2")));
    }

    fn process_row_for_test(pid: u32, name: &str, memory: u64) -> ProcessRow {
        ProcessRow {
            pid,
            name: name.to_owned(),
            cpu: 0.0,
            memory,
            virtual_memory: memory,
            read_bytes_per_second: 0.0,
            written_bytes_per_second: 0.0,
            status: "Sleeping".to_owned(),
            executable: name.to_owned(),
            command: name.to_owned(),
            started_at: 1,
        }
    }
}
