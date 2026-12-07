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

use crate::monitor::Sample;
use eframe::egui::{self, Color32, RichText};
use egui_plot::{Corner, Legend, Line, LineStyle, Plot, PlotPoints};
use std::collections::VecDeque;

const CPU_COLOR: Color32 = Color32::from_rgb(112, 160, 238);
const MEMORY_COLOR: Color32 = Color32::from_rgb(76, 195, 160);
const GPU_COLOR: Color32 = Color32::from_rgb(231, 173, 91);
const DOWNLOAD_COLOR: Color32 = Color32::from_rgb(76, 195, 160);
const UPLOAD_COLOR: Color32 = Color32::from_rgb(172, 137, 235);

pub fn resources(ui: &mut egui::Ui, history: &VecDeque<Sample>, height: f32, id: &str) {
    if history.len() < 2 {
        waiting(ui, height);
        return;
    }

    let reset = chart_controls(ui);
    let mut plot = Plot::new(id)
        .height(height)
        .show_background(false)
        .show_grid([true, true])
        .legend(Legend::default().position(Corner::RightTop))
        .include_y(0.0)
        .include_y(100.0)
        .x_axis_label("Elapsed time (s)")
        .y_axis_label("Usage (%)")
        .allow_zoom(true)
        .allow_drag(true);
    if reset {
        plot = plot.reset();
    }
    plot.show(ui, |plot_ui| {
        plot_ui.line(resource_line(history, "CPU", CPU_COLOR, |sample| {
            Some(sample.cpu)
        }));
        plot_ui.line(resource_line(history, "Memory", MEMORY_COLOR, |sample| {
            Some(sample.memory)
        }));
        if history.iter().any(|sample| sample.gpu.is_some()) {
            plot_ui.line(resource_line(history, "GPU", GPU_COLOR, |sample| {
                sample.gpu
            }));
        }
    });
}

pub fn network(ui: &mut egui::Ui, history: &VecDeque<Sample>, height: f32, id: &str) {
    if history.len() < 2 {
        waiting(ui, height);
        return;
    }

    let reset = chart_controls(ui);
    let mut plot = Plot::new(id)
        .height(height)
        .show_background(false)
        .show_grid([true, true])
        .legend(Legend::default().position(Corner::RightTop))
        .include_y(0.0)
        .x_axis_label("Elapsed time (s)")
        .y_axis_label("Traffic (bytes/s)")
        .allow_zoom(true)
        .allow_drag(true);
    if reset {
        plot = plot.reset();
    }
    plot.show(ui, |plot_ui| {
        plot_ui.line(network_line(
            history,
            "Download",
            DOWNLOAD_COLOR,
            |sample| sample.network_rx,
        ));
        plot_ui.line(network_line(history, "Upload", UPLOAD_COLOR, |sample| {
            sample.network_tx
        }));
    });
}

fn chart_controls(ui: &mut egui::Ui) -> bool {
    let mut reset = false;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Scroll to zoom · drag to pan")
                .size(10.0)
                .color(Color32::from_rgb(130, 143, 162)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            reset = crate::ui::action_button(ui, "Reset view", false, 112.0, 32.0).clicked();
        });
    });
    ui.add_space(4.0);
    reset
}

fn resource_line(
    history: &VecDeque<Sample>,
    name: &str,
    color: Color32,
    value: impl Fn(&Sample) -> Option<f64>,
) -> Line {
    let points = PlotPoints::from_iter(
        history
            .iter()
            .filter_map(|sample| value(sample).map(|value| [sample.elapsed, value])),
    );
    Line::new(points)
        .name(name)
        .width(2.2_f32)
        .color(color)
        .style(LineStyle::Solid)
        .fill(0.0_f32)
}

fn network_line(
    history: &VecDeque<Sample>,
    name: &str,
    color: Color32,
    value: impl Fn(&Sample) -> f64,
) -> Line {
    Line::new(PlotPoints::from_iter(
        history.iter().map(|sample| [sample.elapsed, value(sample)]),
    ))
    .name(name)
    .width(2.2_f32)
    .color(color)
    .style(LineStyle::Solid)
}

fn waiting(ui: &mut egui::Ui, height: f32) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    ui.painter()
        .rect_filled(rect, 5.0, Color32::from_rgb(17, 21, 28));
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Collecting samples…",
        egui::FontId::proportional(13.0),
        Color32::from_rgb(140, 151, 170),
    );
    ui.label(
        RichText::new(
            "Charts update every second. Hover to inspect values; drag or scroll to explore.",
        )
        .size(10.0)
        .color(Color32::from_rgb(130, 143, 162)),
    );
}
