use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::Command,
};

pub(super) struct MemoryRegion {
    pub(super) range: String,
    pub(super) permissions: String,
    pub(super) offset: String,
    pub(super) device: String,
    pub(super) inode: String,
    pub(super) size_bytes: u64,
    pub(super) path: Option<PathBuf>,
    pub(super) label: String,
}

pub(super) struct OpenFileEntry {
    pub(super) descriptor: String,
    pub(super) target: String,
    pub(super) kind: &'static str,
    pub(super) path: Option<PathBuf>,
}

pub(super) fn classify_open_file(target: &str) -> (&'static str, Option<PathBuf>) {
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

pub(super) fn open_in_file_manager(target: &Path) -> Result<PathBuf, String> {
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

pub(super) fn path_from_target(target: &str) -> Option<PathBuf> {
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

pub(super) fn read_memory_map(pid: u32) -> Result<Vec<MemoryRegion>, String> {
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

pub(super) fn parse_memory_region(line: &str) -> Result<MemoryRegion, String> {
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

pub(super) fn read_open_files(pid: u32) -> Result<Vec<OpenFileEntry>, String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_region_parser_extracts_size_permissions_and_path() {
        let region =
            parse_memory_region("7f000000-7f001000 r-xp 00001000 08:01 12345 /usr/lib/example.so")
                .unwrap();
        assert_eq!(region.size_bytes, 4096);
        assert_eq!(region.permissions, "r-xp");
        assert_eq!(region.path, Some(PathBuf::from("/usr/lib/example.so")));
    }

    #[test]
    fn pseudo_file_descriptors_have_no_openable_file_location() {
        for (target, expected_kind) in [
            ("socket:[123]", "SOCKET"),
            ("pipe:[123]", "PIPE"),
            ("anon_inode:[pidfd]", "ANON"),
            ("/dmabuf:123", "ANON"),
        ] {
            let (kind, path) = classify_open_file(target);
            assert_eq!(kind, expected_kind);
            assert!(path.is_none());
        }

        assert_eq!(
            classify_open_file("/dev/dri/card2"),
            ("DEVICE", Some(PathBuf::from("/dev/dri/card2")))
        );
    }
}
