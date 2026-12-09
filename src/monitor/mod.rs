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

mod connections;
mod gpu;
mod sensors;

pub use connections::NetworkConnection;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    process::Command,
    time::{Duration, Instant},
};
use sysinfo::{Disks, Networks, Pid, ProcessStatus, ProcessesToUpdate, Signal, System};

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
    pub network_connections: Vec<NetworkConnection>,
    pub network_connections_error: Option<String>,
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
        let (network_connections, network_connections_error) = match connections::read_connections()
        {
            Ok(connections) => (connections, None),
            Err(error) => (Vec::new(), Some(error)),
        };

        Self {
            system,
            disks: Disks::new_with_refreshed_list(),
            networks,
            network_connections,
            network_connections_error,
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

    pub fn refresh_if_due(&mut self) -> bool {
        if self.last_refresh.elapsed() >= REFRESH_INTERVAL {
            self.refresh();
            true
        } else {
            false
        }
    }

    pub fn refresh(&mut self) {
        let elapsed = self.last_refresh.elapsed().as_secs_f64().max(0.001);
        self.system.refresh_all();
        self.disks.refresh();
        self.networks.refresh();
        match connections::read_connections() {
            Ok(connections) => {
                self.network_connections = connections;
                self.network_connections_error = None;
            }
            Err(error) => {
                self.network_connections.clear();
                self.network_connections_error = Some(error);
            }
        }

        let current_network = network_totals(&self.networks);
        self.network_rx = network_speed(current_network.0, self.last_network.0, elapsed);
        self.network_tx = network_speed(current_network.1, self.last_network.1, elapsed);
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
        push_history_sample(&mut self.history, sample);
        self.last_refresh = Instant::now();
    }

    pub fn memory_percent(&self) -> f32 {
        memory_percent(self.system.used_memory(), self.system.total_memory())
    }

    pub fn processes(&self) -> Vec<ProcessRow> {
        let logical_cpus = self.system.cpus().len();
        let interval = self.last_sample_interval.max(0.001);
        self.system
            .processes()
            .iter()
            .filter(|(_, process)| process.status() != ProcessStatus::Zombie)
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

    pub fn terminate_process(&mut self, target: &ProcessRow) -> Result<(), String> {
        let pid = Pid::from_u32(target.pid);
        if target.pid == std::process::id() {
            return Err("ArchMon cannot terminate itself. Choose another process.".to_owned());
        }
        let Some(process) = self.system.process(pid) else {
            return Err("The process has already exited.".to_owned());
        };
        if !process_identity_matches(process.start_time(), target.started_at) {
            return Err("The process ID now belongs to a different process.".to_owned());
        }

        let current_pid = Pid::from_u32(std::process::id());
        let parents: HashMap<_, _> = self
            .system
            .processes()
            .iter()
            .filter_map(|(pid, process)| process.parent().map(|parent| (*pid, parent)))
            .collect();
        if process_is_ancestor(pid, current_pid, &parents) {
            return Err("ArchMon cannot terminate one of its parent processes.".to_owned());
        }
        let children: HashMap<Pid, Vec<(Pid, u64)>> = self
            .system
            .processes()
            .iter()
            .filter_map(|(child_pid, process)| {
                process
                    .parent()
                    .map(|parent| (parent, (*child_pid, process.start_time())))
            })
            .fold(HashMap::new(), |mut children, (parent, child)| {
                children.entry(parent).or_default().push(child);
                children
            });
        let mut descendants = process_descendants(pid, &children);
        descendants.reverse();
        descendants.push((pid, target.started_at));

        let mut signalled = 0;
        let mut failures = Vec::new();
        for (process_pid, start_time) in descendants {
            let Some(process) = self.system.process(process_pid) else {
                continue;
            };
            if process.start_time() != start_time {
                continue;
            }
            match process.kill_with(Signal::Term) {
                Some(true) => signalled += 1,
                Some(false) => failures.push(format!("PID {} was not permitted", process_pid)),
                None => failures.push(format!("PID {} does not support SIGTERM", process_pid)),
            }
        }
        self.system.refresh_processes(ProcessesToUpdate::All, true);

        if failures.is_empty() && signalled > 0 {
            Ok(())
        } else if signalled > 0 {
            Err(format!(
                "SIGTERM sent to {signalled} process(es), but {}. Permission limits may leave some child processes running.",
                failures.join(", ")
            ))
        } else {
            Err(format!(
                "The operating system did not accept SIGTERM: {}.",
                failures.join(", ")
            ))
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

fn memory_percent(used: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (used as f32 / total as f32 * 100.0).clamp(0.0, 100.0)
    }
}

fn network_speed(current: u64, previous: u64, elapsed_seconds: f64) -> f64 {
    if elapsed_seconds <= 0.0 {
        0.0
    } else {
        current.saturating_sub(previous) as f64 / elapsed_seconds
    }
}

fn process_identity_matches(current_start_time: u64, captured_start_time: u64) -> bool {
    current_start_time == captured_start_time
}

fn process_is_ancestor(possible_ancestor: Pid, process: Pid, parents: &HashMap<Pid, Pid>) -> bool {
    let mut current = parents.get(&process).copied();
    while let Some(parent) = current {
        if parent == possible_ancestor {
            return true;
        }
        current = parents.get(&parent).copied();
    }
    false
}

fn process_descendants(root: Pid, children: &HashMap<Pid, Vec<(Pid, u64)>>) -> Vec<(Pid, u64)> {
    let mut descendants = Vec::new();
    let mut pending = vec![root];
    let mut seen = HashSet::from([root]);
    while let Some(parent) = pending.pop() {
        if let Some(process_children) = children.get(&parent) {
            for (child, start_time) in process_children {
                if seen.insert(*child) {
                    descendants.push((*child, *start_time));
                    pending.push(*child);
                }
            }
        }
    }
    descendants
}

fn push_history_sample(history: &mut VecDeque<Sample>, sample: Sample) {
    if history.len() == HISTORY_LIMIT {
        history.pop_front();
    }
    history.push_back(sample);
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
        assert_eq!(memory_percent(500, 0), 0.0);
        assert_eq!(memory_percent(500, 1000), 50.0);
        assert_eq!(memory_percent(1500, 1000), 100.0);
    }

    #[test]
    fn process_cpu_is_normalized_to_total_system_capacity() {
        assert_eq!(Monitor::normalize_process_cpu(48.0, 16), 3.0);
        assert_eq!(Monitor::normalize_process_cpu(48.0, 0), 0.0);
        assert_eq!(Monitor::normalize_process_cpu(-1.0, 8), 0.0);
    }

    #[test]
    fn network_speed_handles_counters_reset_and_invalid_elapsed_time() {
        assert_eq!(network_speed(2048, 1024, 2.0), 512.0);
        assert_eq!(network_speed(100, 500, 1.0), 0.0);
        assert_eq!(network_speed(2048, 1024, 0.0), 0.0);
    }

    #[test]
    fn process_identity_requires_matching_start_time() {
        assert!(process_identity_matches(1234, 1234));
        assert!(!process_identity_matches(1234, 5678));
    }

    #[test]
    fn process_tree_helpers_find_ancestors_and_descendants() {
        let root = Pid::from_u32(10);
        let child = Pid::from_u32(20);
        let grandchild = Pid::from_u32(30);
        let unrelated = Pid::from_u32(40);
        let parents = HashMap::from([(child, root), (grandchild, child)]);
        assert!(process_is_ancestor(root, grandchild, &parents));
        assert!(!process_is_ancestor(unrelated, grandchild, &parents));

        let children = HashMap::from([(root, vec![(child, 2)]), (child, vec![(grandchild, 3)])]);
        assert_eq!(
            process_descendants(root, &children),
            vec![(child, 2), (grandchild, 3)]
        );
    }

    #[test]
    fn history_is_bounded_and_oldest_sample_is_removed() {
        let mut history = VecDeque::with_capacity(HISTORY_LIMIT);
        for elapsed in 0..=HISTORY_LIMIT {
            push_history_sample(
                &mut history,
                Sample {
                    elapsed: elapsed as f64,
                    ..Sample::default()
                },
            );
        }

        assert_eq!(history.len(), HISTORY_LIMIT);
        assert_eq!(history.front().unwrap().elapsed, 1.0);
        assert_eq!(history.back().unwrap().elapsed, HISTORY_LIMIT as f64);
    }
}
