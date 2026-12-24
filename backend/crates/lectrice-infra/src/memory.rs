//! How much memory this process can still get on Linux: what the kernel calls available, and the free swap, or less when a
//! cgroup (a systemd unit, a container) limits the app. Beyond that the kernel kills a process, and systemd may end the
//! whole app with it.

use std::fs;
use std::path::Path;

use lectrice_domain::{FreeMemory, MemoryProbe};

const MEMINFO: &str = "/proc/meminfo";
const AVAILABLE_KEY: &str = "MemAvailable";
const SWAP_FREE_KEY: &str = "SwapFree";
const KIB: u64 = 1024;
const OWN_CGROUP: &str = "/proc/self/cgroup";
const CGROUP_ROOT: &str = "/sys/fs/cgroup";
/// The line of `/proc/self/cgroup` for cgroup v2; v1 limits are not read.
const V2_PREFIX: &str = "0::/";
/// File cache the kernel gives back before it kills.
const CACHE_KEYS: [&str; 2] = ["inactive_file", "active_file"];

pub struct LinuxMemory;

impl MemoryProbe for LinuxMemory {
    fn free_memory(&self) -> Option<FreeMemory> {
        let meminfo = fs::read_to_string(MEMINFO).ok()?;
        let swap_free = meminfo_bytes(&meminfo, SWAP_FREE_KEY).unwrap_or(0);
        let ram_bytes = meminfo_bytes(&meminfo, AVAILABLE_KEY)?;
        let system = FreeMemory { ram_bytes, with_swap_bytes: ram_bytes + swap_free };
        let own = fs::read_to_string(OWN_CGROUP).unwrap_or_default();
        Some(cgroup_memory(Path::new(CGROUP_ROOT), &own, swap_free).map_or(system, |limited| limited.tighter(system)))
    }
}

fn meminfo_bytes(meminfo: &str, key: &str) -> Option<u64> {
    let (_, value) = meminfo.lines().filter_map(|line| line.split_once(':')).find(|(name, _)| *name == key)?;
    value.trim().trim_end_matches("kB").trim().parse::<u64>().ok().map(|kib| kib * KIB)
}

/// The tightest limits of the app's cgroup and the ones above it; `None` when none is limited.
fn cgroup_memory(root: &Path, own: &str, swap_free: u64) -> Option<FreeMemory> {
    let path = own.lines().find_map(|line| line.strip_prefix(V2_PREFIX))?;
    let group = root.join(path);
    group.ancestors().take_while(|dir| dir.starts_with(root)).filter_map(|dir| group_memory(dir, swap_free)).reduce(FreeMemory::tighter)
}

fn group_memory(dir: &Path, swap_free: u64) -> Option<FreeMemory> {
    let number = |file: &str| fs::read_to_string(dir.join(file)).ok()?.trim().parse::<u64>().ok();
    // "max" (no limit) isn't a number.
    let limit = number("memory.max")?;
    let stat = fs::read_to_string(dir.join("memory.stat")).unwrap_or_default();
    let cache: u64 = stat
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(key, _)| CACHE_KEYS.contains(key))
        .filter_map(|(_, value)| value.parse::<u64>().ok())
        .sum();
    let ram_bytes = limit.saturating_sub(number("memory.current")?.saturating_sub(cache));
    let swap = number("memory.swap.max").map_or(swap_free, |max| max.saturating_sub(number("memory.swap.current").unwrap_or(0)).min(swap_free));
    Some(FreeMemory { ram_bytes, with_swap_bytes: ram_bytes + swap })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1_000_000;

    fn group(dir: &Path, files: &[(&str, &str)]) {
        fs::create_dir_all(dir).unwrap();
        for (name, text) in files {
            fs::write(dir.join(name), text).unwrap();
        }
    }

    #[test]
    fn the_tightest_cgroup_above_the_app_counts() {
        let root = tempfile::tempdir().unwrap();
        let app = root.path().join("user.slice/app.scope");
        group(root.path(), &[("memory.stat", "")]);
        group(
            &root.path().join("user.slice"),
            &[
                ("memory.max", "900000000\n"),
                ("memory.current", "700000000\n"),
                ("memory.stat", "anon 1\ninactive_file 60000000\nactive_file 40000000\n"),
                ("memory.swap.max", "0\n"),
            ],
        );
        group(&app, &[("memory.max", "max\n"), ("memory.current", "500000000\n")]);

        let own = "0::/user.slice/app.scope\n";
        assert_eq!(cgroup_memory(root.path(), own, 50 * MB), Some(FreeMemory { ram_bytes: 300 * MB, with_swap_bytes: 300 * MB }));
        fs::write(app.join("memory.max"), "600000000\n").unwrap();
        assert_eq!(cgroup_memory(root.path(), own, 50 * MB), Some(FreeMemory { ram_bytes: 100 * MB, with_swap_bytes: 150 * MB }), "with the swap it may use");
        assert_eq!(cgroup_memory(root.path(), "1:memory:/x\n", 0), None);
    }

    #[test]
    fn meminfo_is_read_in_kilobytes() {
        let meminfo = "MemTotal:       14028316 kB\nMemAvailable:    3139004 kB\nSwapFree:              0 kB\n";
        assert_eq!(meminfo_bytes(meminfo, AVAILABLE_KEY), Some(3_139_004 * 1024));
        assert_eq!(meminfo_bytes(meminfo, SWAP_FREE_KEY), Some(0));
        assert_eq!(meminfo_bytes(meminfo, "MemFree"), None);
    }

    #[test]
    fn this_computer_says_how_much_is_left() {
        let free = LinuxMemory.free_memory().unwrap();
        assert!(free.ram_bytes > MB && free.with_swap_bytes >= free.ram_bytes);
    }
}
