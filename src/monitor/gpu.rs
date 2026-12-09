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

use super::sensors;
use std::{fs, path::Path, process::Command};

#[derive(Clone, Default)]
pub struct GpuInfo {
    pub name: String,
    pub utilization: Option<f32>,
    pub memory_used: Option<u64>,
    pub memory_total: Option<u64>,
    pub temperature: Option<f32>,
}

pub fn read_gpu_info() -> GpuInfo {
    read_nvidia_smi().unwrap_or_else(read_drm_gpu)
}

fn read_nvidia_smi() -> Option<GpuInfo> {
    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_nvidia_smi_line(&String::from_utf8_lossy(&output.stdout))
}

fn parse_nvidia_smi_line(output: &str) -> Option<GpuInfo> {
    let mut fields = output.lines().next()?.split(',').map(str::trim);
    let name = fields.next()?.to_owned();
    let utilization = fields.next()?.parse().ok();
    let memory_used = fields.next()?.parse::<u64>().ok()?.checked_mul(1024 * 1024);
    let memory_total = fields.next()?.parse::<u64>().ok()?.checked_mul(1024 * 1024);
    let temperature = fields.next()?.parse().ok();
    Some(GpuInfo {
        name,
        utilization,
        memory_used,
        memory_total,
        temperature,
    })
}

fn read_drm_gpu() -> GpuInfo {
    let Ok(cards) = fs::read_dir("/sys/class/drm") else {
        return GpuInfo::default();
    };
    for card in cards.flatten() {
        let card_name = card.file_name().to_string_lossy().into_owned();
        let Some(index) = card_name.strip_prefix("card") else {
            continue;
        };
        if index.is_empty() || !index.chars().all(|char| char.is_ascii_digit()) {
            continue;
        }

        let device = card.path().join("device");
        let Some(name) =
            read_trimmed(device.join("vendor")).and_then(|vendor| match vendor.as_str() {
                "0x1002" => Some("AMD GPU"),
                "0x8086" => Some("Intel GPU"),
                "0x10de" => Some("NVIDIA GPU"),
                _ => None,
            })
        else {
            continue;
        };

        let utilization = read_number(device.join("gpu_busy_percent")).map(|value| value as f32);
        let memory_used = read_number(device.join("mem_info_vram_used"));
        let memory_total = read_number(device.join("mem_info_vram_total"));
        let temperature = sensors::read_hwmon_temperature(&device.join("hwmon"))
            .into_iter()
            .max_by(f32::total_cmp);
        return GpuInfo {
            name: name.to_owned(),
            utilization,
            memory_used,
            memory_total,
            temperature,
        };
    }
    GpuInfo::default()
}

fn read_trimmed(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|contents| contents.trim().to_owned())
}

fn read_number(path: impl AsRef<Path>) -> Option<u64> {
    read_trimmed(path)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nvidia_csv_fixture() {
        let gpu = parse_nvidia_smi_line("NVIDIA Test GPU, 42, 768, 4096, 51").unwrap();

        assert_eq!(gpu.name, "NVIDIA Test GPU");
        assert_eq!(gpu.utilization, Some(42.0));
        assert_eq!(gpu.memory_used, Some(768 * 1024 * 1024));
        assert_eq!(gpu.memory_total, Some(4096 * 1024 * 1024));
        assert_eq!(gpu.temperature, Some(51.0));
    }

    #[test]
    fn rejects_incomplete_nvidia_fixture() {
        assert!(parse_nvidia_smi_line("NVIDIA Test GPU").is_none());
        assert!(parse_nvidia_smi_line("").is_none());
    }
}
