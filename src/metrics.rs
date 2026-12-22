//! Reading CPU, memory and local disk usage from Linux interfaces.

use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reading {
    pub percent: u8,
    pub used: u64,
    pub total: u64,
}

impl Reading {
    pub fn from_used_total(used: u64, total: u64) -> Self {
        let percent = percent_of(used, total);
        Self {
            percent,
            used,
            total,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskInfo {
    pub mount: String,
    pub reading: Reading,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub cpu: Reading,
    pub memory: Reading,
    pub root: Reading,
    pub others: Vec<DiskInfo>,
}

impl Snapshot {
    pub fn initial(cpu: &mut CpuSampler) -> Self {
        let memory = read_memory();
        let (root, others) = read_disks();
        Self {
            cpu: Reading {
                percent: cpu.current(),
                used: 0,
                total: 0,
            },
            memory,
            root,
            others,
        }
    }

    pub fn refresh(cpu: &mut CpuSampler) -> Self {
        let percent = cpu.sample();
        let memory = read_memory();
        let (root, others) = read_disks();
        Self {
            cpu: Reading {
                percent,
                used: 0,
                total: 0,
            },
            memory,
            root,
            others,
        }
    }
}

fn percent_of(used: u64, total: u64) -> u8 {
    if total == 0 {
        return 0;
    }
    let value = (used as f64 / total as f64 * 100.0).round();
    value.clamp(0.0, 100.0) as u8
}

/// Raw CPU counters from the aggregate `cpu` line in `/proc/stat`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CpuTimes {
    pub busy: u64,
    pub total: u64,
}

impl CpuTimes {
    fn since_boot_percent(self) -> u8 {
        percent_of(self.busy, self.total)
    }

    fn percent_since(self, previous: Self) -> Option<u8> {
        let total_delta = self.total.saturating_sub(previous.total);
        if total_delta == 0 {
            return None;
        }
        let busy_delta = self.busy.saturating_sub(previous.busy);
        Some(percent_of(busy_delta, total_delta))
    }
}

pub struct CpuSampler {
    previous: CpuTimes,
    current: u8,
}

impl CpuSampler {
    pub fn new() -> Self {
        let previous = read_cpu_times().unwrap_or_default();
        let current = previous.since_boot_percent();
        Self { previous, current }
    }

    pub fn current(&self) -> u8 {
        self.current
    }

    pub fn sample(&mut self) -> u8 {
        let Some(now) = read_cpu_times() else {
            return self.current;
        };
        if let Some(percent) = now.percent_since(self.previous) {
            self.current = percent;
        }
        self.previous = now;
        self.current
    }
}

fn read_cpu_times() -> Option<CpuTimes> {
    let text = fs::read_to_string("/proc/stat").ok()?;
    parse_cpu_times(&text)
}

fn parse_cpu_times(text: &str) -> Option<CpuTimes> {
    let line = text
        .lines()
        .find(|line| line.starts_with("cpu ") || *line == "cpu")?;
    let mut fields = line.split_whitespace();
    fields.next()?; // "cpu"
    let values: Vec<u64> = fields
        .take(8)
        .map(|value| value.parse::<u64>().ok())
        .collect::<Option<Vec<u64>>>()?;
    if values.len() < 4 {
        return None;
    }
    let total: u64 = values.iter().sum();
    let idle = values[3] + values.get(4).copied().unwrap_or(0);
    Some(CpuTimes {
        busy: total.saturating_sub(idle),
        total,
    })
}

fn read_memory() -> Reading {
    match fs::read_to_string("/proc/meminfo") {
        Ok(text) => parse_memory(&text),
        Err(_) => Reading::default(),
    }
}

fn parse_memory(text: &str) -> Reading {
    let mut values: HashMap<&str, u64> = HashMap::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else {
            continue;
        };
        let Some(value) = parts.next().and_then(|value| value.parse::<u64>().ok()) else {
            continue;
        };
        values.insert(key.trim_end_matches(':'), value);
    }
    let total_kib = values.get("MemTotal").copied().unwrap_or(0);
    let available_kib = if let Some(value) = values.get("MemAvailable") {
        *value
    } else {
        let free = values.get("MemFree").copied().unwrap_or(0);
        let buffers = values.get("Buffers").copied().unwrap_or(0);
        let cached = values.get("Cached").copied().unwrap_or(0);
        let reclaimable = values.get("SReclaimable").copied().unwrap_or(0);
        let shmem = values.get("Shmem").copied().unwrap_or(0);
        free.saturating_add(buffers)
            .saturating_add(cached)
            .saturating_add(reclaimable)
            .saturating_sub(shmem)
    };
    let total = total_kib.saturating_mul(1024);
    let available = available_kib.min(total_kib).saturating_mul(1024);
    Reading::from_used_total(total.saturating_sub(available), total)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MountEntry {
    mount: String,
    fstype: String,
    source: String,
}

fn read_disks() -> (Reading, Vec<DiskInfo>) {
    let root = statvfs_reading(Path::new("/")).unwrap_or_default();
    let Some(text) = fs::read_to_string("/proc/self/mountinfo").ok() else {
        return (root, Vec::new());
    };
    let entries = parse_mountinfo(&text);
    let mut seen = HashSet::new();
    let mut others = Vec::new();
    for entry in entries {
        if !is_other_local_disk(&entry) {
            continue;
        }
        if !seen.insert(entry.mount.clone()) {
            continue;
        }
        if let Some(reading) = statvfs_reading(Path::new(&entry.mount)) {
            others.push(DiskInfo {
                mount: entry.mount,
                reading,
            });
        }
    }
    others.sort_by(|a, b| a.mount.cmp(&b.mount));
    (root, others)
}

fn unescape_mount(value: &str) -> String {
    // mountinfo escapes space, tab, newline and backslash as octal byte
    // sequences; other bytes, including UTF-8, are passed through unchanged.
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\' && index + 3 < bytes.len() {
            let digits = &bytes[index + 1..index + 4];
            if digits.iter().all(|byte| (b'0'..=b'7').contains(byte)) {
                let code = digits
                    .iter()
                    .fold(0u8, |acc, digit| (acc << 3) | (digit - b'0'));
                out.push(code);
                index += 4;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_mountinfo(text: &str) -> Vec<MountEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 10 {
            continue;
        }
        let Some(separator) = fields.iter().position(|field| *field == "-") else {
            continue;
        };
        if separator + 2 >= fields.len() {
            continue;
        }
        entries.push(MountEntry {
            mount: unescape_mount(fields[4]),
            fstype: fields[separator + 1].to_string(),
            source: unescape_mount(fields[separator + 2]),
        });
    }
    entries
}

fn is_other_local_disk(entry: &MountEntry) -> bool {
    let mount = entry.mount.as_str();
    if mount == "/" {
        return false;
    }
    if !entry.source.starts_with("/dev/") || entry.source.starts_with("/dev/loop") {
        return false;
    }
    if mount == "/snap" || mount.starts_with("/snap/") {
        return false;
    }
    if mount == "/boot/efi" || mount == "/efi" || mount.starts_with("/boot/efi/") {
        return false;
    }
    if matches!(
        entry.fstype.as_str(),
        "squashfs"
            | "iso9660"
            | "udf"
            | "overlay"
            | "tmpfs"
            | "devtmpfs"
            | "proc"
            | "sysfs"
            | "devpts"
            | "cgroup"
            | "cgroup2"
            | "autofs"
            | "efivarfs"
            | "ramfs"
            | "nsfs"
            | "nfs"
            | "nfs4"
            | "cifs"
            | "smb3"
            | "9p"
    ) {
        return false;
    }
    !entry.source.starts_with("/dev/loop")
}

// statvfs fields are u64 on 64-bit Linux and 32-bit on some other targets.
#[allow(clippy::unnecessary_cast)]
fn statvfs_reading(path: &Path) -> Option<Reading> {
    let c_path = CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    let result = unsafe { libc::statvfs(c_path.as_ptr(), stats.as_mut_ptr()) };
    if result != 0 {
        return None;
    }
    let stats = unsafe { stats.assume_init() };
    let block_size = if stats.f_frsize > 0 {
        stats.f_frsize as u64
    } else {
        stats.f_bsize as u64
    };
    let total = (stats.f_blocks as u64).saturating_mul(block_size);
    let free = (stats.f_bfree as u64).saturating_mul(block_size);
    let available = (stats.f_bavail as u64).saturating_mul(block_size);
    let used = total.saturating_sub(free);
    // Match df's Use% column, which excludes blocks reserved for root from the
    // denominator so a filesystem used by normal applications reaches 100%.
    let percent = percent_of(used, used.saturating_add(available));
    Some(Reading {
        percent,
        used,
        total,
    })
}

pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_times_ignore_guest_fields_and_use_deltas() {
        let first = parse_cpu_times("cpu  100 0 100 800 0 0 0 0 50 0\ncpu0 1 2 3 4\n").unwrap();
        assert_eq!(first.total, 1000);
        assert_eq!(first.busy, 200);
        assert_eq!(first.since_boot_percent(), 20);

        let second = parse_cpu_times("cpu  150 0 150 900 0 0 0 0 0 0\n").unwrap();
        // Delta: busy 100, total 200 -> 50%.
        assert_eq!(second.percent_since(first), Some(50));
        assert_eq!(second.percent_since(second), None);
    }

    #[test]
    fn cpu_sampler_keeps_value_when_no_time_passed() {
        let times = CpuTimes {
            busy: 25,
            total: 100,
        };
        assert_eq!(times.since_boot_percent(), 25);
        assert_eq!(times.percent_since(times), None);
    }

    #[test]
    fn memory_uses_mem_available() {
        let reading = parse_memory(
            "MemTotal:       16384000 kB\nMemFree:         1000000 kB\nMemAvailable:    8192000 kB\nCached:          4000000 kB\n",
        );
        assert_eq!(reading.total, 16_384_000 * 1024);
        assert_eq!(reading.used, (16_384_000 - 8_192_000) * 1024);
        assert_eq!(reading.percent, 50);
    }

    #[test]
    fn memory_falls_back_when_mem_available_is_missing() {
        let reading = parse_memory(
            "MemTotal: 1000 kB\nMemFree: 100 kB\nBuffers: 100 kB\nCached: 200 kB\nSReclaimable: 50 kB\nShmem: 50 kB\n",
        );
        assert_eq!(reading.used, 600 * 1024);
        assert_eq!(reading.percent, 60);
    }

    #[test]
    fn mountinfo_unescapes_and_filters_local_disks() {
        let text = concat!(
            "22 1 8:1 / / rw,relatime shared:1 - ext4 /dev/sda1 rw\n",
            "23 22 8:2 / /home rw,relatime shared:2 - ext4 /dev/sda2 rw\n",
            "24 22 0:5 / /snap/core/1 ro - squashfs /dev/loop0 ro\n",
            "25 22 259:1 / /boot/efi rw - vfat /dev/nvme0n1p1 rw\n",
            "26 22 0:25 / /mnt/My\\040Disk rw - exfat /dev/sdb1 rw\n",
            "27 22 0:26 / /run/user/1000 rw - tmpfs tmpfs rw\n",
            "28 22 0:27 / /srv/share rw - nfs4 server:/share rw\n",
            "29 22 0:28 / /mnt/Диск\\0401 rw - ext4 /dev/sdc1 rw\n"
        );
        let entries = parse_mountinfo(text);
        let mut others: Vec<MountEntry> = entries.into_iter().filter(is_other_local_disk).collect();
        others.sort_by(|a, b| a.mount.cmp(&b.mount));
        let mounts: Vec<&str> = others.iter().map(|entry| entry.mount.as_str()).collect();
        assert_eq!(mounts, vec!["/home", "/mnt/My Disk", "/mnt/Диск 1"]);
    }

    #[test]
    fn mountinfo_unescapes_only_valid_octal_sequences() {
        assert_eq!(unescape_mount("/mnt/a\\040b"), "/mnt/a b");
        assert_eq!(unescape_mount("/mnt/a\\134b"), "/mnt/a\\b");
        assert_eq!(unescape_mount("/mnt/a\\04"), "/mnt/a\\04");
        assert_eq!(unescape_mount("/mnt/Ошибка\\011x"), "/mnt/Ошибка\tx");
    }

    #[test]
    fn statvfs_reads_root() {
        let reading = statvfs_reading(Path::new("/")).unwrap();
        assert!(reading.total > 0);
        assert!(reading.used <= reading.total);
        assert!(reading.percent <= 100);
    }

    #[test]
    fn size_formatting_is_readable() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1024), "1.0 KiB");
        assert_eq!(format_size(1024 * 1024), "1.0 MiB");
        assert_eq!(format_size(16 * 1024 * 1024 * 1024), "16.0 GiB");
        assert_eq!(format_size(500 * 1024 * 1024 * 1024), "500.0 GiB");
    }
}
