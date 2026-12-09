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
    monitor::{Monitor, REFRESH_INTERVAL},
    ui::{self, Page},
};
use eframe::egui::{self, Align, Color32, Layout, RichText};
use std::time::Duration;

pub struct MonitorApp {
    monitor: Monitor,
    page: Page,
    process_page: ui::processes::ProcessPageState,
    history_page: ui::history::HistoryPageState,
    networking_page: ui::networking::NetworkingPageState,
}

impl MonitorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::set_theme(&cc.egui_ctx);
        let monitor = Monitor::new();
        let mut history_page = ui::history::HistoryPageState::default();
        history_page.observe_applications(&monitor.processes());
        Self {
            monitor,
            page: Page::Overview,
            process_page: ui::processes::ProcessPageState::default(),
            history_page,
            networking_page: ui::networking::NetworkingPageState::default(),
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("ArchMon")
                    .size(17.0)
                    .strong()
                    .color(Color32::from_rgb(232, 236, 243)),
            );
        });
        ui.add_space(28.0);
        ui.label(
            RichText::new("SYSTEM")
                .size(10.0)
                .strong()
                .color(Color32::from_rgb(111, 124, 146)),
        );
        ui.add_space(8.0);

        for page in Page::ALL {
            let selected = self.page == page;
            let response = ui::nav_item(ui, page.label(), selected);
            if response.clicked() {
                self.page = page;
            }
            ui.add_space(3.0);
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.add_space(13.0);
            ui.label(
                RichText::new(format!("Kernel  {}", self.monitor.kernel))
                    .size(10.0)
                    .color(Color32::from_rgb(133, 145, 165)),
            );
            ui.label(
                RichText::new(format!("Uptime  {}", self.monitor.uptime()))
                    .size(10.0)
                    .color(Color32::from_rgb(133, 145, 165)),
            );
            ui.add_space(5.0);
            ui.label(
                RichText::new("Arch Linux")
                    .size(11.0)
                    .strong()
                    .color(Color32::from_rgb(112, 184, 232)),
            );
        });
    }

    fn page_content(&mut self, ui: &mut egui::Ui) {
        match self.page {
            Page::Overview => ui::dashboard::show(ui, &self.monitor),
            Page::Hardware => ui::hardware::show(ui, &self.monitor),
            Page::Processes => ui::processes::show(ui, &mut self.monitor, &mut self.process_page),
            Page::Networking => ui::networking::show(ui, &self.monitor, &mut self.networking_page),
            Page::History => ui::history::show(ui, &mut self.monitor, &mut self.history_page),
            Page::System => ui::system::show(ui, &self.monitor),
            Page::About => ui::about::show(ui),
        }
    }

    fn title_bar(ctx: &egui::Context) {
        let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        egui::TopBottomPanel::top("window_title_bar")
            .exact_height(48.0)
            .frame(
                egui::Frame::default()
                    .fill(Color32::from_rgb(13, 16, 22))
                    .inner_margin(egui::Margin::symmetric(14.0, 6.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let drag_width = (ui.available_width() - 160.0).max(120.0);
                    let (drag_rect, drag_response) = ui.allocate_exact_size(
                        egui::vec2(drag_width, 34.0),
                        egui::Sense::click_and_drag(),
                    );
                    ui.painter().text(
                        drag_rect.left_center() + egui::vec2(4.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        "ArchMon",
                        egui::FontId::proportional(14.0),
                        Color32::from_rgb(224, 230, 239),
                    );
                    if drag_response.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    if drag_response.double_clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::window_control(ui, "X", true)
                            .on_hover_text("Close")
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if ui::window_control(ui, "□", false)
                            .on_hover_text(if maximized { "Restore" } else { "Maximize" })
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                        }
                        if ui::window_control(ui, "−", false)
                            .on_hover_text("Minimize")
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    });
                });
            });
    }
}

impl eframe::App for MonitorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.monitor.refresh_if_due() {
            self.history_page
                .observe_applications(&self.monitor.processes());
        }
        Self::title_bar(ctx);

        egui::SidePanel::left("navigation")
            .exact_width(212.0)
            .frame(
                egui::Frame::default()
                    .fill(Color32::from_rgb(18, 22, 29))
                    .inner_margin(egui::Margin::symmetric(19.0, 15.0)),
            )
            .show(ctx, |ui| self.sidebar(ui));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(Color32::from_rgb(13, 16, 22))
                    .inner_margin(egui::Margin::symmetric(30.0, 25.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.heading(self.page.label());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new("Updated every second")
                                        .size(11.0)
                                        .color(Color32::from_rgb(133, 145, 165)),
                                );
                            });
                        });
                        ui.add_space(18.0);
                        self.page_content(ui);
                    });
            });

        ctx.request_repaint_after(Duration::from_millis(250).min(REFRESH_INTERVAL));
    }
}
