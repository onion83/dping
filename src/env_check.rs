use std::process::Command;

/// Environment check result
#[derive(Debug)]
pub struct EnvInfo {
    pub os: String,
    pub kernel_version: String,
    pub cpu_count: usize,
    pub memory_gb: f64,
    pub virtualization: String,
    pub mtr_available: bool,
}

/// Run environment self-check at startup
pub fn check_environment() -> EnvInfo {
    let os = detect_os();
    let kernel_version = detect_kernel_version();
    let cpu_count = num_cpus::get();
    let memory_gb = detect_memory();
    let virtualization = detect_virtualization();
    let mtr_available = check_command("mtr");

    let info = EnvInfo {
        os,
        kernel_version,
        cpu_count,
        memory_gb,
        virtualization,
        mtr_available,
    };

    print_env_info(&info);
    info
}

fn detect_os() -> String {
    if cfg!(target_os = "macos") {
        "macOS".into()
    } else if cfg!(target_os = "linux") {
        "Linux".into()
    } else {
        std::env::consts::OS.into()
    }
}

fn detect_kernel_version() -> String {
    if cfg!(target_os = "macos") {
        let output = Command::new("uname").arg("-r").output();
        match output {
            Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
            Err(_) => "unknown".into(),
        }
    } else {
        // Linux: try uname -r
        let output = Command::new("uname").arg("-r").output();
        match output {
            Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
            Err(_) => "unknown".into(),
        }
    }
}

fn detect_memory() -> f64 {
    if cfg!(target_os = "macos") {
        let output = Command::new("sysctl")
            .args(["-n", "hw.memsize"])
            .output();
        match output {
            Ok(o) => {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                s.parse::<f64>().unwrap_or(0.0) / 1_073_741_824.0 // bytes -> GB
            }
            Err(_) => 0.0,
        }
    } else if cfg!(target_os = "linux") {
        // Parse /proc/meminfo
        if let Ok(content) = std::fs::read_to_string("/proc/meminfo") {
            for line in content.lines() {
                if line.starts_with("MemTotal:") {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 2 {
                        return parts[1].parse::<f64>().unwrap_or(0.0) / 1_048_576.0; // kB -> GB
                    }
                }
            }
        }
        0.0
    } else {
        0.0
    }
}

fn detect_virtualization() -> String {
    if cfg!(target_os = "linux") {
        // Check systemd-detect-virt or /proc/cpuinfo
        if let Ok(output) = Command::new("systemd-detect-virt").output() {
            return String::from_utf8_lossy(&output.stdout).trim().to_string();
        }
        // Fallback: check /proc/1/cgroup for docker/lxc
        if let Ok(content) = std::fs::read_to_string("/proc/1/cgroup") {
            if content.contains("docker") {
                return "docker".into();
            }
            if content.contains("lxc") {
                return "lxc".into();
            }
        }
        "baremetal".into()
    } else if cfg!(target_os = "macos") {
        "baremetal (macOS)".into()
    } else {
        "unknown".into()
    }
}

fn check_command(cmd: &str) -> bool {
    Command::new("which")
        .arg(cmd)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn print_env_info(info: &EnvInfo) {
    eprintln!("==========================================");
    eprintln!("  dping - Environment Check");
    eprintln!("==========================================");
    eprintln!("  OS              : {}", info.os);
    eprintln!("  Kernel          : {}", info.kernel_version);
    eprintln!("  CPU Cores       : {}", info.cpu_count);
    eprintln!("  Memory          : {:.1} GB", info.memory_gb);
    eprintln!("  Virtualization  : {}", info.virtualization);
    eprintln!("  MTR available   : {}", if info.mtr_available { "yes" } else { "NO (soft warning)" });
    if !info.mtr_available {
        eprintln!("  WARNING: mtr not found, MTR probe will be unavailable.");
    }
    eprintln!("==========================================");
}
