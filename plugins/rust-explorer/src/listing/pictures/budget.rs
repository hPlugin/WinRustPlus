//! Limit retained BGRA pixels per Explorer window. No memory is reserved up front.
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

const MIB: usize = 1 << 20;
const DEFAULT: usize = 48 * MIB;

/// Target 1/128 of physical memory and 1/64 of available memory, rounded down
/// in 8 MiB steps. A small working set survives pressure for back navigation.
fn limit(total: u64, available: u64) -> usize {
    if total == 0 || available > total {
        return DEFAULT;
    }
    let blocks = (total / (1024 << 20)).min(available / (512 << 20));
    blocks.clamp(1, 12) as usize * 8 * MIB
}

pub(super) fn current() -> usize {
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return DEFAULT;
    }
    limit(status.ullTotalPhys, status.ullAvailPhys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_pressure_reduces_the_pixel_budget() {
        let gib = 1u64 << 30;
        assert_eq!(limit(32 * gib, 18 * gib), 96 * MIB);
        assert_eq!(limit(32 * gib, 3 * gib), 48 * MIB);
        assert_eq!(limit(32 * gib, gib), 16 * MIB);
        assert_eq!(limit(32 * gib, 0), 8 * MIB);
        assert_eq!(limit(4 * gib, 3 * gib), 32 * MIB);
        assert_eq!(limit(0, 0), DEFAULT);
        assert_eq!(limit(4 * gib, 5 * gib), DEFAULT);
    }
}
