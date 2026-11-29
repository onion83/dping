use std::process::Command;

/// System UDP buffer tuning guard.
///
/// On creation, reads current kernel buffer limits and attempts to raise them
/// if they are below the configured buffer size. On Drop, restores original values.
///
/// Only effective on Linux (via sysctl) and macOS (via sysctl).
/// Requires appropriate privileges (root or CAP_NET_ADMIN) to actually change values.
#[derive(Debug)]
pub struct SystemTuningGuard {
    original_rmem_max: Option<u64>,
    original_wmem_max: Option<u64>,
    tuned_rmem: bool,
    tuned_wmem: bool,
    platform: &'static str,
    debug: bool,
}

impl SystemTuningGuard {
    /// Create a new tuning guard. Reads current kernel limits and attempts to
    /// raise them to at least `desired_buffer_size` bytes if they are lower.
    ///
    /// Returns `None` if the OS is unsupported (Windows, etc.) — callers should
    /// handle this gracefully.
    pub fn try_new(desired_buffer_size: usize, debug: bool) -> Option<Self> {
        if std::env::var("DPING_TUNE_KERNEL").as_deref() != Ok("1") {
            if debug {
                eprintln!("[tuning] Kernel settings unchanged; opt in with DPING_TUNE_KERNEL=1");
            }
            return None;
        }
        if cfg!(target_os = "linux") {
            Some(Self::new_linux(desired_buffer_size, debug))
        } else if cfg!(target_os = "macos") {
            Some(Self::new_macos(desired_buffer_size, debug))
        } else {
            if debug {
                eprintln!("[tuning] System tuning not supported on this OS, skipping");
            }
            None
        }
    }

    fn new_linux(desired: usize, debug: bool) -> Self {
        let mut guard = SystemTuningGuard {
            original_rmem_max: None,
            original_wmem_max: None,
            tuned_rmem: false,
            tuned_wmem: false,
            platform: "linux",
            debug,
        };

        // Read current values
        let rmem = read_sysctl_u64("net.core.rmem_max");
        let wmem = read_sysctl_u64("net.core.wmem_max");

        if let Some(v) = rmem {
            guard.original_rmem_max = Some(v);
            if debug {
                eprintln!("[tuning] net.core.rmem_max = {} ({} KiB)", v, v / 1024);
            }
        }
        if let Some(v) = wmem {
            guard.original_wmem_max = Some(v);
            if debug {
                eprintln!("[tuning] net.core.wmem_max = {} ({} KiB)", v, v / 1024);
            }
        }

        let desired = desired as u64;
        // rmem_max/wmem_max are just upper limits — setting them large costs nothing.
        // Use at least 256 MiB so high-speed transfers don't hit kernel caps.
        let target = desired.max(256 * 1024 * 1024);

        // Tune rmem_max
        if let Some(current) = rmem {
            if current < target {
                if debug {
                    eprintln!(
                        "[tuning] net.core.rmem_max: {} -> {} (current too low for {} KiB buffers)",
                        current,
                        target,
                        desired / 1024
                    );
                }
                if write_sysctl("net.core.rmem_max", target) {
                    guard.tuned_rmem = true;
                    if debug {
                        eprintln!("[tuning] net.core.rmem_max set to {}", target);
                    }
                } else if debug {
                    eprintln!(
                        "[warn] Failed to set net.core.rmem_max (need root?). \
                         UDP recv buffer will be capped at {} ({} KiB). \
                         Fix: sudo sysctl -w net.core.rmem_max={}",
                        current,
                        current / 1024,
                        target
                    );
                }
            }
        } else if debug {
            eprintln!("[warn] Cannot read net.core.rmem_max, skipping rmem tuning");
        }

        // Tune wmem_max
        if let Some(current) = wmem {
            if current < target {
                if debug {
                    eprintln!(
                        "[tuning] net.core.wmem_max: {} -> {} (current too low for {} KiB buffers)",
                        current,
                        target,
                        desired / 1024
                    );
                }
                if write_sysctl("net.core.wmem_max", target) {
                    guard.tuned_wmem = true;
                    if debug {
                        eprintln!("[tuning] net.core.wmem_max set to {}", target);
                    }
                } else if debug {
                    eprintln!(
                        "[warn] Failed to set net.core.wmem_max (need root?). \
                         UDP send buffer will be capped at {} ({} KiB). \
                         Fix: sudo sysctl -w net.core.wmem_max={}",
                        current,
                        current / 1024,
                        target
                    );
                }
            }
        } else if debug {
            eprintln!("[warn] Cannot read net.core.wmem_max, skipping wmem tuning");
        }

        guard
    }

    fn new_macos(desired: usize, debug: bool) -> Self {
        let mut guard = SystemTuningGuard {
            original_rmem_max: None,
            original_wmem_max: None,
            tuned_rmem: false,
            tuned_wmem: false,
            platform: "macos",
            debug,
        };

        // macOS: kern.ipc.maxsockbuf is the global cap
        let maxsockbuf = read_sysctl_u64("kern.ipc.maxsockbuf");
        let recvspace = read_sysctl_u64("net.inet.udp.recvspace");
        let sendspace = read_sysctl_u64("net.inet.udp.sendspace");

        if let Some(v) = maxsockbuf {
            if debug {
                eprintln!("[tuning] kern.ipc.maxsockbuf = {} ({} KiB)", v, v / 1024);
            }
        }
        if let Some(v) = recvspace {
            guard.original_rmem_max = Some(v);
            if debug {
                eprintln!("[tuning] net.inet.udp.recvspace = {} ({} KiB)", v, v / 1024);
            }
        }
        if let Some(v) = sendspace {
            guard.original_wmem_max = Some(v);
            if debug {
                eprintln!("[tuning] net.inet.udp.sendspace = {} ({} KiB)", v, v / 1024);
            }
        }

        let desired = desired as u64;
        // Socket buffer limits are just upper bounds — setting large costs nothing.
        // Use at least 256 MiB so high-speed transfers don't hit kernel caps.
        let target = desired.max(256 * 1024 * 1024);

        // macOS socket buffer cap is typically 2x maxsockbuf for UDP
        // If recvspace < target, try to increase it
        if let Some(current) = recvspace {
            if current < target {
                // Also need to ensure maxsockbuf is large enough
                if let Some(msb) = maxsockbuf {
                    if msb < target * 2 {
                        if debug {
                            eprintln!("[tuning] kern.ipc.maxsockbuf: {} -> {}", msb, target * 2);
                        }
                        if write_sysctl("kern.ipc.maxsockbuf", target * 2) && debug {
                            eprintln!("[tuning] kern.ipc.maxsockbuf set to {}", target * 2);
                        }
                    }
                }
                if debug {
                    eprintln!("[tuning] net.inet.udp.recvspace: {} -> {}", current, target);
                }
                if write_sysctl("net.inet.udp.recvspace", target) {
                    guard.tuned_rmem = true;
                    if debug {
                        eprintln!("[tuning] net.inet.udp.recvspace set to {}", target);
                    }
                } else if debug {
                    eprintln!(
                        "[warn] Failed to set net.inet.udp.recvspace (need root?). \
                         Fix: sudo sysctl -w net.inet.udp.recvspace={}",
                        target
                    );
                }
            }
        }

        // If sendspace < target, try to increase it
        if let Some(current) = sendspace {
            if current < target {
                if debug {
                    eprintln!("[tuning] net.inet.udp.sendspace: {} -> {}", current, target);
                }
                if write_sysctl("net.inet.udp.sendspace", target) {
                    guard.tuned_wmem = true;
                    if debug {
                        eprintln!("[tuning] net.inet.udp.sendspace set to {}", target);
                    }
                } else if debug {
                    eprintln!(
                        "[warn] Failed to set net.inet.udp.sendspace (need root?). \
                         Fix: sudo sysctl -w net.inet.udp.sendspace={}",
                        target
                    );
                }
            }
        }

        guard
    }

    /// Read the current effective limit for the given direction.
    pub fn current_limit(&self, direction: &str) -> Option<u64> {
        match direction {
            "recv" => {
                let key = if self.platform == "linux" {
                    "net.core.rmem_max"
                } else {
                    "net.inet.udp.recvspace"
                };
                read_sysctl_u64(key)
            }
            "send" => {
                let key = if self.platform == "linux" {
                    "net.core.wmem_max"
                } else {
                    "net.inet.udp.sendspace"
                };
                read_sysctl_u64(key)
            }
            _ => None,
        }
    }
}

impl Drop for SystemTuningGuard {
    fn drop(&mut self) {
        // Restore original values only for values we actually changed
        if self.tuned_rmem {
            if let Some(orig) = self.original_rmem_max {
                let key = if self.platform == "linux" {
                    "net.core.rmem_max"
                } else {
                    "net.inet.udp.recvspace"
                };
                if write_sysctl(key, orig) {
                    if self.debug {
                        eprintln!("[tuning] Restored {} to {}", key, orig);
                    }
                } else if self.debug {
                    eprintln!("[warn] Failed to restore {} to {}", key, orig);
                }
            }
        }

        if self.tuned_wmem {
            if let Some(orig) = self.original_wmem_max {
                let key = if self.platform == "linux" {
                    "net.core.wmem_max"
                } else {
                    "net.inet.udp.sendspace"
                };
                if write_sysctl(key, orig) {
                    if self.debug {
                        eprintln!("[tuning] Restored {} to {}", key, orig);
                    }
                } else if self.debug {
                    eprintln!("[warn] Failed to restore {} to {}", key, orig);
                }
            }
        }
    }
}

/// Read a sysctl value as u64. Returns None on failure.
fn read_sysctl_u64(key: &str) -> Option<u64> {
    // Try /proc/sys on Linux first (faster, no subprocess)
    if cfg!(target_os = "linux") {
        let proc_path = format!("/proc/sys/{}", key.replace('.', "/"));
        if let Ok(content) = std::fs::read_to_string(&proc_path) {
            if let Ok(v) = content.trim().parse::<u64>() {
                return Some(v);
            }
        }
    }

    // Fallback to sysctl command (works on both Linux and macOS)
    Command::new("sysctl")
        .args(["-n", key])
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<u64>()
                .ok()
        })
}

/// Write a sysctl value. Returns true on success.
fn write_sysctl(key: &str, value: u64) -> bool {
    Command::new("sysctl")
        .args(["-w", &format!("{}={}", key, value)])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Check if system tuning is likely to be needed (i.e., current limits are
/// below the desired buffer size). Returns a diagnostic message if so.
pub fn check_buffer_limits(desired_recv: usize, desired_send: usize) -> Vec<String> {
    let mut warnings = Vec::new();

    if cfg!(target_os = "linux") {
        if let Some(v) = read_sysctl_u64("net.core.rmem_max") {
            if (v as usize) < desired_recv {
                warnings.push(format!(
                    "net.core.rmem_max={} ({} KiB) < desired {} KiB → \
                     sysctl -w net.core.rmem_max={}",
                    v,
                    v / 1024,
                    desired_recv / 1024,
                    desired_recv
                ));
            }
        }
        if let Some(v) = read_sysctl_u64("net.core.wmem_max") {
            if (v as usize) < desired_send {
                warnings.push(format!(
                    "net.core.wmem_max={} ({} KiB) < desired {} KiB → \
                     sysctl -w net.core.wmem_max={}",
                    v,
                    v / 1024,
                    desired_send / 1024,
                    desired_send
                ));
            }
        }
    } else if cfg!(target_os = "macos") {
        if let Some(v) = read_sysctl_u64("net.inet.udp.recvspace") {
            if (v as usize) < desired_recv {
                warnings.push(format!(
                    "net.inet.udp.recvspace={} ({} KiB) < desired {} KiB → \
                     sysctl -w net.inet.udp.recvspace={}",
                    v,
                    v / 1024,
                    desired_recv / 1024,
                    desired_recv
                ));
            }
        }
        if let Some(v) = read_sysctl_u64("net.inet.udp.sendspace") {
            if (v as usize) < desired_send {
                warnings.push(format!(
                    "net.inet.udp.sendspace={} ({} KiB) < desired {} KiB → \
                     sysctl -w net.inet.udp.sendspace={}",
                    v,
                    v / 1024,
                    desired_send / 1024,
                    desired_send
                ));
            }
        }
    }

    warnings
}
