//! What this machine has free: memory, from `/proc/meminfo` (on macOS, from
//! `vm_stat`), and disk, by `statvfs` on the folder the working copies are
//! in. The runner starts no unattended run below a machine's floors.

use nix::sys::statvfs::statvfs;
use std::path::Path;

/// The memory a new process could have, in MB; `None` where it cannot be read.
#[cfg(not(target_os = "macos"))]
pub fn free_memory_mb() -> Option<i64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    available_mb(&text)
}

/// The memory a new process could have, in MB; `None` where it cannot be read.
///
/// NOT PROVEN ON A MAC: nothing here has run on macOS. The reading of
/// `vm_stat`'s words is tested on a copy of them typed from its manual's
/// form; that this is what a Mac's `vm_stat` writes today, and that the
/// figure is a fair one to hold a floor against, is to be shown on a Mac.
#[cfg(target_os = "macos")]
pub fn free_memory_mb() -> Option<i64> {
    let said = std::process::Command::new("/usr/bin/vm_stat").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    vm_stat_available_mb(&String::from_utf8_lossy(&said.stdout))
}

/// `MemAvailable` of a `/proc/meminfo`, in MB.
#[cfg(any(not(target_os = "macos"), test))]
fn available_mb(meminfo: &str) -> Option<i64> {
    let line = meminfo.lines().find(|line| line.starts_with("MemAvailable:"))?;
    let kb: i64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb / 1_024)
}

/// What macOS could give a new process without swapping, of a `vm_stat`, in
/// MB: its free, speculative and inactive pages, at the page size its first
/// line states. macOS has no `MemAvailable`; this is the nearest to it (what
/// is free, and what is kept only as a cache), and it leaves out what the
/// compressor could still squeeze.
#[cfg(any(target_os = "macos", test))]
fn vm_stat_available_mb(vm_stat: &str) -> Option<i64> {
    let page: i64 = vm_stat.lines().next()?.split("page size of ").nth(1)?.split_whitespace().next()?.parse().ok()?;
    let pages = |name: &str| -> Option<i64> {
        let line = vm_stat.lines().find(|line| line.strip_prefix(name).is_some_and(|rest| rest.starts_with(':')))?;
        line.rsplit(':').next()?.trim().trim_end_matches('.').parse().ok()
    };
    let free = pages("Pages free")?;
    let inactive = pages("Pages inactive")?;
    // Older systems do not state it.
    let speculative = pages("Pages speculative").unwrap_or(0);
    Some((free + inactive + speculative).checked_mul(page)? / (1_024 * 1_024))
}

/// The disk left to this user on the volume a folder is on, in MB.
pub fn free_disk_mb(folder: &Path) -> Option<i64> {
    let seen = statvfs(folder).ok()?;
    let bytes = (seen.blocks_available() as u128) * (seen.fragment_size() as u128);
    i64::try_from(bytes / (1_024 * 1_024)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_available_is_read_in_megabytes() {
        let meminfo = "MemTotal:       16000000 kB\nMemFree:         1000000 kB\nMemAvailable:    8192000 kB\n";
        assert_eq!(available_mb(meminfo), Some(8_000));
        assert_eq!(available_mb("MemTotal: 1 kB\n"), None);
    }

    #[test]
    fn a_macs_free_memory_is_read_in_megabytes() {
        let vm_stat = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free:                               10000.\nPages active:                            300000.\nPages inactive:                          200000.\nPages speculative:                         6000.\nPages throttled:                              0.\nPages wired down:                        100000.\nPages purgeable:                           5000.\n\"Translation faults\":                  123456789.\nFile-backed pages:                       150000.\n";
        // 216000 pages of 16384 bytes.
        assert_eq!(vm_stat_available_mb(vm_stat), Some(3_375));
        let older = "Mach Virtual Memory Statistics: (page size of 4096 bytes)\nPages free:                          256.\nPages inactive:                      256.\n";
        assert_eq!(vm_stat_available_mb(older), Some(2));
        assert_eq!(vm_stat_available_mb("Mach Virtual Memory Statistics: (page size of 4096 bytes)\nPages active: 5.\n"), None);
        assert_eq!(vm_stat_available_mb(""), None);
    }

    #[test]
    fn this_machine_says_what_it_has_free() {
        assert!(free_memory_mb().is_some_and(|mb| mb > 0));
        let scratch = tempfile::tempdir().unwrap();
        assert!(free_disk_mb(scratch.path()).is_some_and(|mb| mb >= 0));
        assert_eq!(free_disk_mb(&scratch.path().join("not/there")), None);
    }
}
