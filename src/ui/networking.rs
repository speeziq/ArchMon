use crate::{monitor::Monitor, ui};
use eframe::egui::{self, Color32, RichText};

#[derive(Default)]
pub struct NetworkingPageState {
    query: String,
}

pub fn show(ui: &mut egui::Ui, monitor: &Monitor, state: &mut NetworkingPageState) {
    ui::section(ui, "Network connections", |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Filter").strong());
            ui.add(
                egui::TextEdit::singleline(&mut state.query)
                    .hint_text("IP address, port, protocol or state")
                    .desired_width(360.0),
            );
            if ui::action_button(ui, "Clear", false, 70.0, 36.0).clicked() {
                state.query.clear();
            }
        });

        if let Some(error) = &monitor.network_connections_error {
            ui.colored_label(Color32::from_rgb(245, 137, 137), error);
            return;
        }

        let query = state.query.trim().to_lowercase();
        let connections: Vec<_> = monitor
            .network_connections
            .iter()
            .filter(|connection| {
                query.is_empty()
                    || connection.protocol.to_lowercase().contains(&query)
                    || connection.local_endpoint().to_lowercase().contains(&query)
                    || connection.remote_endpoint().to_lowercase().contains(&query)
                    || connection.state.to_lowercase().contains(&query)
            })
            .collect();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} connections · {} TCP · {} UDP",
                    connections.len(),
                    connections
                        .iter()
                        .filter(|connection| connection.protocol == "TCP")
                        .count(),
                    connections
                        .iter()
                        .filter(|connection| connection.protocol == "UDP")
                        .count()
                ))
                .size(11.0)
                .color(Color32::from_rgb(140, 151, 170)),
            );
            ui.label(
                RichText::new(
                    "Read from Linux /proc; some process details may require permissions.",
                )
                .size(10.0)
                .color(Color32::from_rgb(119, 133, 153)),
            );
        });
        ui.add_space(10.0);

        egui::ScrollArea::horizontal()
            .id_salt("network_connections_horizontal")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width().max(800.0));
                ui.horizontal(|ui| {
                    header(ui, "PROTOCOL", 100.0);
                    header(ui, "LOCAL ADDRESS", 230.0);
                    header(ui, "REMOTE ADDRESS", 230.0);
                    header(ui, "STATE", 140.0);
                });
                egui::ScrollArea::vertical()
                    .id_salt("network_connections_vertical")
                    .max_height(600.0)
                    .auto_shrink([false, false])
                    .show_rows(ui, 36.0, connections.len(), |ui, rows| {
                        for row in rows {
                            let connection = connections[row];
                            let fill = if row.is_multiple_of(2) {
                                Color32::from_rgb(25, 30, 39)
                            } else {
                                Color32::from_rgb(21, 25, 33)
                            };
                            egui::Frame::default()
                                .fill(fill)
                                .rounding(egui::Rounding::same(5.0))
                                .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.add_sized(
                                            [100.0, 28.0],
                                            egui::Label::new(
                                                RichText::new(connection.protocol).strong().color(
                                                    if connection.protocol == "TCP" {
                                                        Color32::from_rgb(112, 160, 238)
                                                    } else {
                                                        Color32::from_rgb(76, 195, 160)
                                                    },
                                                ),
                                            ),
                                        );
                                        ui.add_sized(
                                            [230.0, 28.0],
                                            egui::Label::new(
                                                RichText::new(connection.local_endpoint())
                                                    .monospace()
                                                    .size(11.0),
                                            )
                                            .truncate(),
                                        );
                                        ui.add_sized(
                                            [230.0, 28.0],
                                            egui::Label::new(
                                                RichText::new(connection.remote_endpoint())
                                                    .monospace()
                                                    .size(11.0),
                                            )
                                            .truncate(),
                                        );
                                        ui.add_sized(
                                            [140.0, 28.0],
                                            egui::Label::new(connection.state.as_str()),
                                        );
                                    });
                                });
                        }
                    });
            });
        if connections.is_empty() {
            ui.label(if query.is_empty() {
                "No network connections found."
            } else {
                "No connections match this filter."
            });
        }
    });
}

fn header(ui: &mut egui::Ui, text: &str, width: f32) {
    ui.add_sized(
        [width, 32.0],
        egui::Label::new(
            RichText::new(text)
                .size(10.0)
                .strong()
                .color(Color32::from_rgb(132, 145, 164)),
        ),
    );
}
