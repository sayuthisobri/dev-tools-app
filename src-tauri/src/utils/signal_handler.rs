use signal_hook::{consts::SIGSEGV, iterator::Signals};
use std::thread;
use tracing::{error, info};

pub fn setup_signal_handlers() {
    // Check if signal handling is supported on this platform
    if !is_signal_handling_supported() {
        info!("Signal handling not supported on this platform, skipping setup");
        return;
    }

    // Use a safer approach to signal handling
    match Signals::new(&[SIGSEGV]) {
        Ok(mut signals) => {
            thread::spawn(move || {
                for sig in signals.forever() {
                    match sig {
                        SIGSEGV => {
                            error!("Segmentation fault detected - likely unsafe code crash");
                            // Log additional context if available
                            log_crash_context();
                            // In production, you might want to restart or notify user
                            std::process::exit(1);
                        }
                        _ => {
                            info!("Received signal: {:?}", sig);
                        }
                    }
                }
            });
        }
        Err(e) => {
            error!("Failed to create signal handler: {}. Skipping signal handler setup.", e);
        }
    }
}

fn is_signal_handling_supported() -> bool {
    // Signal handling may not be supported in all environments (e.g., some sandboxed environments)
    // We can add platform-specific checks here if needed
    #[cfg(target_os = "macos")]
    {
        // On macOS, signal handling works in most cases, but we can add additional checks
        true
    }
    #[cfg(target_os = "linux")]
    {
        true
    }
    #[cfg(target_os = "windows")]
    {
        // Windows has limited signal support, SIGSEGV equivalent is different
        false
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        false
    }
}

fn log_crash_context() {
    // Log current state, memory usage, etc.
    if let Ok(mem_info) = sys_info::mem_info() {
        error!("Memory info at crash: total={}, avail={}", mem_info.total, mem_info.avail);
    }
}