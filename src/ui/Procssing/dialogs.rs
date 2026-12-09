use super::procfs::{self, MemoryRegion, OpenFileEntry};
use crate::{
    monitor::{Monitor, ProcessRow},
    ui,
};
use eframe::egui::{self, Color32, RichText};

pub(super) enum ProcessDialog {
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

pub(super) fn process_actions(
    ui: &mut egui::Ui,
    selected: Option<&ProcessRow>,
) -> Option<ProcessDialog> {
    let enabled = selected.is_some();
    let current_pid = std::process::id();
    let button_width = ((ui.available_width() - 36.0) / 4.0).clamp(112.0, 160.0);
    let mut action = None;
    ui.horizontal(|ui| {
        for (label, dialog) in [
            ("Kill process", 0),
            ("Memory map", 1),
            ("Properties", 2),
            ("Open files", 3),
        ] {
            let action_enabled = enabled
                && !(dialog == 0 && selected.is_some_and(|process| process.pid == current_pid));
            let response = ui.add_enabled_ui(action_enabled, |ui| {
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
                        result: procfs::read_memory_map(process.pid),
                    },
                    2 => ProcessDialog::Properties(process.clone()),
                    _ => ProcessDialog::OpenFiles {
                        pid: process.pid,
                        name: process.name.clone(),
                        result: procfs::read_open_files(process.pid),
                    },
                });
            }
        }
    });
    action
}

pub(super) fn render_dialog(
    ctx: &egui::Context,
    monitor: &mut Monitor,
    dialog: &mut Option<ProcessDialog>,
) {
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
                        "Send SIGTERM to {} (PID {}) and its child processes?",
                        process.name, process.pid
                    ));
                    ui.label("The application may save its state and exit gracefully.");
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
                    text: result.err().unwrap_or_else(|| {
                        format!("SIGTERM sent to {} and its child processes.", process.name)
                    }),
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
                location_error = procfs::open_in_file_manager(&path).err();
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
                location_error = procfs::open_in_file_manager(&path).err();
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
