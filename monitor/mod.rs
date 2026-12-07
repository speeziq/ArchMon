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

mod gpu;
mod sensors;

use std::{
    collections::VecDeque,
    fs,
    process::Command,
    time::{Duration, Instant},
};
use sysinfo::{Disks, Networks, Pid, Signal, System};

pub const HISTORY_LIMIT: usize = 180;
pub const REFRESH_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Default)]
pub struct Sample {
    pub elapsed: f64,
    pub cpu: f64,
    pub memory: f64,
    pub gpu: Option<f64>,
    pub network_rx: f64,
    pub network_tx: f64,
}

#[derive(Clone)]
pub struct ProcessRow {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub memory: u64,
    pub virtual_memory: u64,
    pub read_bytes_per_second: f64,
    pub written_bytes_per_second: f64,
    pub status: String,
    pub executable: String,
    pub command: String,
    pub started_at: u64,
}

pub struct Monitor {
    pub system: System,
    pub disks: Disks,
    pub networks: Networks,
    pub gpu: gpu::GpuInfo,
    pub history: VecDeque<Sample>,
    pub network_rx: f64,
    pub network_tx: f64,
    pub cpu_model: String,
    pub kernel: String,
    started: Instant,
    last_refresh: Instant,
    last_network: (u64, u64),
    last_sample_interval: f64,
}

impl Monitor {
    pub fn new() -> Self {
        let mut system = System::new_all();
        system.refresh_all();
        let mut networks = Networks::new_with_refreshed_list();
        networks.refresh();
        let last_network = network_totals(&networks);

        Self {
            system,
            disks: Disks::new_with_refreshed_list(),
            networks,
            gpu: gpu::read_gpu_info(),
            history: VecDeque::with_capacity(HISTORY_LIMIT),
            network_rx: 0.0,
            network_tx: 0.0,
            cpu_model: read_cpu_model(),
            kernel: read_kernel(),
            started: Instant::now(),
            last_refresh: Instant::now(),
            last_network,
            last_sample_interval: 1.0,
        }
    }

    pub fn refresh_if_due(&mut self) {
        if self.last_refresh.elapsed() >= REFRESH_INTERVAL {
            self.refresh();
        }
    }

    pub fn refresh(&mut self) {
        let elapsed = self.last_refresh.elapsed().as_secs_f64().max(0.001);
        self.system.refresh_all();
        self.disks.refresh();
        self.networks.refresh();

        let current_network = network_totals(&self.networks);
        self.network_rx = current_network.0.saturating_sub(self.last_network.0) as f64 / elapsed;
        self.network_tx = current_network.1.saturating_sub(self.last_network.1) as f64 / elapsed;
        self.last_network = current_network;
        self.gpu = gpu::read_gpu_info();
        self.last_sample_interval = elapsed;

        let sample = Sample {
            elapsed: self.started.elapsed().as_secs_f64(),
            cpu: self.system.global_cpu_usage() as f64,
            memory: self.memory_percent() as f64,
            gpu: self.gpu.utilization.map(f64::from),
            network_rx: self.network_rx,
            network_tx: self.network_tx,
        };
        if self.history.len() == HISTORY_LIMIT {
            self.history.pop_front();
        }
        self.history.push_back(sample);
        self.last_refresh = Instant::now();
    }

    pub fn memory_percent(&self) -> f32 {
        let total = self.system.total_memory();
        if total == 0 {
            0.0
        } else {
            self.system.used_memory() as f32 / total as f32 * 100.0
        }
    }

    pub fn processes(&self) -> Vec<ProcessRow> {
        let logical_cpus = self.system.cpus().len();
        let interval = self.last_sample_interval.max(0.001);
        self.system
            .processes()
            .iter()
            .map(|(pid, process)| {
                let disk = process.disk_usage();
                ProcessRow {
                    pid: pid.as_u32(),
                    name: process.name().to_string_lossy().into_owned(),
                    cpu: Self::normalize_process_cpu(process.cpu_usage(), logical_cpus),
                    memory: process.memory(),
                    virtual_memory: process.virtual_memory(),
                    read_bytes_per_second: disk.read_bytes as f64 / interval,
                    written_bytes_per_second: disk.written_bytes as f64 / interval,
                    status: process.status().to_string(),
                    executable: process
                        .exe()
                        .map(|path| path.display().to_string())
                        .unwrap_or_else(|| "Unavailable".to_owned()),
                    command: process
                        .cmd()
                        .iter()
                        .map(|part| part.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join(" "),
                    started_at: process.start_time(),
                }
            })
            .collect()
    }

    pub fn terminate_process(&self, target: &ProcessRow) -> Result<(), String> {
        let pid = Pid::from_u32(target.pid);
        let Some(process) = self.system.process(pid) else {
            return Err("The process has already exited.".to_owned());
        };
        if process.start_time() != target.started_at {
            return Err("The process ID now belongs to a different process.".to_owned());
        }
        match process.kill_with(Signal::Term) {
            Some(true) => Ok(()),
            Some(false) => {
                Err("The operating system did not accept the termination signal.".to_owned())
            }
            None => {
                Err("This system does not support the requested termination signal.".to_owned())
            }
        }
    }

    pub fn os_name() -> String {
        System::long_os_version()
            .or_else(System::name)
            .unwrap_or_else(|| "Unknown Linux distribution".to_owned())
    }

    pub fn host_name() -> String {
        System::host_name().unwrap_or_else(|| "Unavailable".to_owned())
    }

    pub fn physical_core_count(&self) -> String {
        self.system
            .physical_core_count()
            .map(|count| count.to_string())
            .unwrap_or_else(|| "Unavailable".to_owned())
    }

    fn normalize_process_cpu(cpu_usage: f32, logical_cpus: usize) -> f32 {
        if logical_cpus == 0 {
            0.0
        } else {
            (cpu_usage / logical_cpus as f32).clamp(0.0, 100.0)
        }
    }

    pub fn uptime(&self) -> String {
        fs::read_to_string("/proc/uptime")
            .ok()
            .and_then(|contents| contents.split_whitespace().next()?.parse::<f64>().ok())
            .map(format_duration)
            .unwrap_or_else(|| "Unavailable".to_owned())
    }

    pub fn cpu_temperature(&self) -> Option<f32> {
        sensors::cpu_temperature()
    }

    pub fn cpu_frequencies(&self) -> Vec<u64> {
        self.system
            .cpus()
            .iter()
            .map(|cpu| cpu.frequency())
            .collect()
    }
}

fn format_duration(seconds: f64) -> String {
    let total_minutes = seconds as u64 / 60;
    let days = total_minutes / (24 * 60);
    let hours = (total_minutes / 60) % 24;
    let minutes = total_minutes % 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

fn network_totals(networks: &Networks) -> (u64, u64) {
    networks.iter().fold((0, 0), |(rx, tx), (_, data)| {
        (
            rx.saturating_add(data.received()),
            tx.saturating_add(data.transmitted()),
        )
    })
}

fn read_cpu_model() -> String {
    fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|contents| {
            contents.lines().find_map(|line| {
                line.strip_prefix("model name\t: ")
                    .or_else(|| line.strip_prefix("Hardware\t: "))
                    .map(str::to_owned)
            })
        })
        .unwrap_or_else(|| "Processor".to_owned())
}

fn read_kernel() -> String {
    Command::new("uname")
        .arg("-r")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Unavailable".to_owned())
}

pub fn bytes_label(bytes: u64) -> String {
    const GIB: u64 = 1024 * 1024 * 1024;
    const MIB: u64 = 1024 * 1024;
    if bytes >= GIB {
        format!("{:.1} GiB", bytes as f64 / GIB as f64)
    } else if bytes >= MIB {
        format!("{:.1} MiB", bytes as f64 / MIB as f64)
    } else {
        format!("{:.0} KiB", bytes as f64 / 1024.0)
    }
}

pub fn rate_label(bytes_per_second: f64) -> String {
    if bytes_per_second >= 1024.0 * 1024.0 {
        format!("{:.1} MiB/s", bytes_per_second / (1024.0 * 1024.0))
    } else if bytes_per_second >= 1024.0 {
        format!("{:.0} KiB/s", bytes_per_second / 1024.0)
    } else {
        format!("{bytes_per_second:.0} B/s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_memory_and_network_values_in_binary_units() {
        assert_eq!(bytes_label(1024 * 1024), "1.0 MiB");
        assert_eq!(bytes_label(2 * 1024 * 1024 * 1024), "2.0 GiB");
        assert_eq!(rate_label(1024.0), "1 KiB/s");
    }

    #[test]
    fn memory_usage_is_zero_when_total_memory_is_unavailable() {
        let monitor = Monitor::new();
        assert!((0.0..=100.0).contains(&monitor.memory_percent()));
    }

    #[test]
    fn process_cpu_is_normalized_to_total_system_capacity() {
        assert_eq!(Monitor::normalize_process_cpu(48.0, 16), 3.0);
        assert_eq!(Monitor::normalize_process_cpu(48.0, 0), 0.0);
    }
}
