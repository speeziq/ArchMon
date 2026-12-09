use crate::monitor::ProcessRow;
use std::cmp::Reverse;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ProcessSort {
    Cpu,
    Memory,
    Name,
}

pub(super) fn sort_processes(processes: &mut [ProcessRow], sort: ProcessSort) {
    match sort {
        ProcessSort::Cpu => processes.sort_by(|a, b| b.cpu.total_cmp(&a.cpu)),
        ProcessSort::Memory => processes.sort_by_key(|process| Reverse(process.memory)),
        ProcessSort::Name => processes.sort_by_key(|process| process.name.to_lowercase()),
    }
}

pub(super) fn process_matches_query(process: &ProcessRow, query: &str) -> bool {
    if query.trim().is_empty() {
        return true;
    }
    let application_name = super::icons::application_display_name(process);
    process_matches_query_with_application_name(process, query, application_name.as_deref())
}

fn process_matches_query_with_application_name(
    process: &ProcessRow,
    query: &str,
    application_name: Option<&str>,
) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }

    [
        process.name.as_str(),
        process.executable.as_str(),
        process.command.as_str(),
        process.status.as_str(),
    ]
    .iter()
    .any(|value| value.to_lowercase().contains(&query))
        || process.pid.to_string().contains(&query)
        || application_name.is_some_and(|name| name.to_lowercase().contains(&query))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(pid: u32, name: &str, memory: u64) -> ProcessRow {
        ProcessRow {
            pid,
            name: name.to_owned(),
            cpu: 0.0,
            memory,
            virtual_memory: memory,
            read_bytes_per_second: 0.0,
            written_bytes_per_second: 0.0,
            status: "Sleeping".to_owned(),
            executable: format!("/usr/bin/{name}"),
            command: format!("{name} --example"),
            started_at: 1,
        }
    }

    #[test]
    fn filter_matches_case_insensitive_process_fields_and_pid() {
        let process = row(4242, "archmon", 100);
        assert!(process_matches_query(&process, " ARCH "));
        assert!(process_matches_query(&process, "424"));
        assert!(process_matches_query(&process, "/usr/bin/archmon"));
        assert!(process_matches_query(&process, "--example"));
        assert!(!process_matches_query(&process, "missing"));
        assert!(process_matches_query_with_application_name(
            &process,
            "text editor",
            Some("Text Editor")
        ));
    }

    #[test]
    fn memory_sort_orders_largest_first() {
        let mut processes = vec![row(10, "small", 100), row(20, "large", 500)];
        sort_processes(&mut processes, ProcessSort::Memory);
        assert_eq!(processes[0].name, "large");
    }
}
