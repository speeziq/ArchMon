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

use std::{fs, path::Path};

pub fn cpu_temperature() -> Option<f32> {
    let sensors = fs::read_dir("/sys/class/hwmon").ok()?;
    sensors
        .flatten()
        .filter_map(|sensor| {
            let name = fs::read_to_string(sensor.path().join("name")).ok()?;
            matches!(
                name.trim(),
                "coretemp" | "k10temp" | "zenpower" | "cpu_thermal" | "acpitz"
            )
            .then(|| read_hwmon_sensor_temperature(&sensor.path()))
        })
        .flatten()
        .max_by(f32::total_cmp)
}

pub fn read_hwmon_temperature(root: &Path) -> Vec<f32> {
    let Ok(sensors) = fs::read_dir(root) else {
        return Vec::new();
    };
    sensors
        .flatten()
        .flat_map(|sensor| read_hwmon_sensor_temperature(&sensor.path()))
        .collect()
}

fn read_hwmon_sensor_temperature(sensor: &Path) -> Vec<f32> {
    let Ok(entries) = fs::read_dir(sensor) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with("temp") || !name.ends_with("_input") {
                return None;
            }
            parse_temperature_millidegrees(&fs::read_to_string(entry.path()).ok()?)
        })
        .collect()
}

fn parse_temperature_millidegrees(value: &str) -> Option<f32> {
    value
        .trim()
        .parse::<f32>()
        .ok()
        .map(|millidegrees| millidegrees / 1000.0)
        .filter(|temperature| (1.0..=150.0).contains(temperature))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temperature_filter_accepts_realistic_values_and_rejects_missing_data() {
        assert_eq!(parse_temperature_millidegrees("44000"), Some(44.0));
        assert_eq!(parse_temperature_millidegrees("not-a-number"), None);
        assert_eq!(parse_temperature_millidegrees("151000"), None);
    }
}
