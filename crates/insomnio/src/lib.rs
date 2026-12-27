use std::{io, process::id};
use windows_sys::Win32::System::{Threading::GetCurrentProcess, 
    ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS}};
// use models::Handle;
use std::ffi::c_void;
use std::mem::size_of;

pub fn get_current_pid() -> u32 {
    id()
}

pub fn get_current_process() -> *mut c_void {
    unsafe {
        return GetCurrentProcess();
    }
}

pub fn get_process_stats() -> io::Result<PROCESS_MEMORY_COUNTERS>{
    let process= get_current_process();
    let mut counters = PROCESS_MEMORY_COUNTERS::default();
    let cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let yayyy = unsafe {
        GetProcessMemoryInfo(process, &mut counters, cb)
    };
    if yayyy == 0 {
        return  Err(io::Error::last_os_error());
    }
    Ok(counters)
}


#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn test_current_pid() {
        assert_eq!(get_current_pid(), std::process::id());
    }

    #[test]
    fn test_process_handle() {
        let handle = get_current_process();

        assert!(!handle.is_null());
    }

    #[test]
    fn test_process_stats() {
        let stats = get_process_stats().unwrap();

        assert!(stats.PeakWorkingSetSize > 0);
    }

    #[test]
    fn test_working_set() {
        let stats = get_process_stats().unwrap();

        assert!(stats.WorkingSetSize <= stats.PeakWorkingSetSize);
    }

    #[test]
    fn test_structure_size() {
        let stats = get_process_stats().unwrap();

        assert_eq!(
            stats.cb as usize,
            size_of::<PROCESS_MEMORY_COUNTERS>()
        );
    }

    #[test]
    fn test_peak_memory_monotonicity() {
        let before = get_process_stats().unwrap();
        let after = get_process_stats().unwrap();

        assert!(
            after.PeakWorkingSetSize >= before.PeakWorkingSetSize
        );
    }
    #[test]
    fn display_memory_stats() {
        let stats = get_process_stats().unwrap();
    
        let mib = 1024.0 * 1024.0;
    
        println!("PID: {}", get_current_pid());
        println!("Structure size: {} bytes", stats.cb);
        println!("Page faults: {}", stats.PageFaultCount);
        println!("Working set: {:.3} MiB",
            stats.WorkingSetSize as f64 / mib);
        println!("Peak working set: {:.3} MiB",
            stats.PeakWorkingSetSize as f64 / mib);
        println!("Commit charge: {:.3} MiB",
            stats.PagefileUsage as f64 / mib);
    }
}
