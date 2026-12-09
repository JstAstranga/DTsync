use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::{process, screen, ScrcpyManager};

impl ScrcpyManager {
    pub fn get_live_bandwidth_mbps(&self) -> f32 {
        let mut pids: Vec<u32> = self
            .active_device_processes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .values()
            .copied()
            .collect();
        for &m_pid in self
            .mirror_processes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .values()
        {
            if !pids.contains(&m_pid) {
                pids.push(m_pid);
            }
        }
        if pids.is_empty() {
            return 0.0;
        }
        let current_bytes = process::get_total_process_read_bytes(&pids);
        let mut last_guard = self.last_io_bytes.lock().unwrap_or_else(|p| p.into_inner());
        let now = std::time::Instant::now();
        let (last_time, last_bytes) = *last_guard;
        let elapsed = now.duration_since(last_time).as_secs_f32();
        if elapsed < 0.5 {
            return 0.0;
        }
        *last_guard = (now, current_bytes);
        if current_bytes >= last_bytes && last_bytes > 0 {
            ((current_bytes - last_bytes) as f32 * 8.0) / (elapsed * 1_000_000.0)
        } else {
            0.0
        }
    }

    pub fn allocate_port_for_device(&self, serial: &str, user_id: u32) -> u16 {
        let base_port = match user_id {
            0 | 1 => 27183,
            2 => 27184,
            3 => 27185,
            4 => 27186,
            10 => 27184,
            13 | 999 => 27185,
            150 => 27186,
            other => 27187 + (other % 5) as u16,
        };

        if serial.is_empty() || serial == "serial" {
            return base_port;
        }

        let mgr_ptr = Arc::as_ptr(&self.allocated_device_ports) as usize;
        type PendingPortMap = Mutex<HashMap<(usize, String, u32), std::time::Instant>>;
        static PENDING_DEVICE_PORTS: std::sync::LazyLock<PendingPortMap> =
            std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

        let key = (serial.to_string(), user_id);
        let procs = self
            .active_device_processes
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let mut ports = self
            .allocated_device_ports
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let mut pending = PENDING_DEVICE_PORTS
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let now = std::time::Instant::now();
        pending.retain(|_, ts| now.duration_since(*ts) < std::time::Duration::from_secs(15));
        ports.retain(|k, _| {
            procs.get(k).is_some_and(|&pid| pid != 0)
                || pending
                    .get(&(mgr_ptr, k.0.clone(), k.1))
                    .is_some_and(|ts| now.duration_since(*ts) < std::time::Duration::from_secs(15))
        });

        if let Some(&existing) = ports.get(&key) {
            pending.insert((mgr_ptr, key.0, key.1), now);
            return existing;
        }

        let used_ports: std::collections::HashSet<u16> = ports
            .iter()
            .filter(|(k, _)| *k != &key)
            .map(|(_, &p)| p)
            .collect();

        let mut candidate = base_port;
        let mut step = 0u16;
        let is_reserved_band = |p: u16| (27196..=27250).contains(&p);
        while used_ports.contains(&candidate)
            || is_reserved_band(candidate)
            || procs
                .iter()
                .any(|((s, u), &pid)| s != serial && *u == user_id && pid != 0 && step == 0)
        {
            step += 1;
            // First try free secondary ports 27193..=27195 (outside mirror 27196..27250), then jump above 27250
            candidate = match step {
                1 => 27193,
                2 => 27194,
                3 => 27195,
                n => 27250 + (n - 3),
            };
            if step > 100 {
                break;
            }
        }
        ports.insert(key.clone(), candidate);
        pending.insert((mgr_ptr, key.0, key.1), now);
        candidate
    }

    pub fn allocate_mirror_port_for_device(&self, serial: &str) -> u16 {
        let mut hash: u32 = 0;
        for b in serial.bytes() {
            hash = hash.wrapping_mul(31).wrapping_add(b as u32);
        }
        let mgr_ptr = Arc::as_ptr(&self.allocated_mirror_ports) as usize;
        static PENDING_MIRROR_PORTS: std::sync::LazyLock<
            Mutex<HashMap<(usize, String), std::time::Instant>>,
        > = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

        let procs = self
            .mirror_processes
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let mut ports = self
            .allocated_mirror_ports
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let mut pending = PENDING_MIRROR_PORTS
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let now = std::time::Instant::now();
        pending.retain(|_, ts| now.duration_since(*ts) < std::time::Duration::from_secs(15));
        ports.retain(|s, _| {
            procs.get(s).is_some_and(|&pid| pid != 0)
                || pending
                    .get(&(mgr_ptr, s.clone()))
                    .is_some_and(|ts| now.duration_since(*ts) < std::time::Duration::from_secs(15))
        });
        if let Some(&existing) = ports.get(serial) {
            pending.insert((mgr_ptr, serial.to_string()), now);
            return existing;
        }
        let used: std::collections::HashSet<u16> = ports
            .iter()
            .filter(|(s, _)| s.as_str() != serial)
            .map(|(_, &p)| p)
            .collect();
        let band_len = 31u16; // 27220..=27250
        let start = (hash % band_len as u32) as u16;
        let mut chosen = 27220 + start;
        for offset in 0..band_len {
            let candidate = 27220 + ((start + offset) % band_len);
            if !used.contains(&candidate) {
                chosen = candidate;
                break;
            }
        }
        ports.insert(serial.to_string(), chosen);
        pending.insert((mgr_ptr, serial.to_string()), now);
        chosen
    }

    pub fn allocate_screen_off_port_for_device(&self, serial: &str) -> u16 {
        let base = screen::screen_off_port_for_serial(serial);
        let mgr_ptr = Arc::as_ptr(&self.allocated_screen_off_ports) as usize;
        static PENDING_SCREEN_PORTS: std::sync::LazyLock<
            Mutex<HashMap<(usize, String), std::time::Instant>>,
        > = std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

        let procs = self
            .screen_off_serials
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let mut ports = self
            .allocated_screen_off_ports
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let mut pending = PENDING_SCREEN_PORTS
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let now = std::time::Instant::now();
        pending.retain(|_, ts| now.duration_since(*ts) < std::time::Duration::from_secs(15));
        ports.retain(|s, _| {
            procs.get(s).is_some_and(|&pid| pid != 0)
                || pending
                    .get(&(mgr_ptr, s.clone()))
                    .is_some_and(|ts| now.duration_since(*ts) < std::time::Duration::from_secs(15))
        });
        let used: std::collections::HashSet<u16> = ports
            .iter()
            .filter(|(s, _)| s.as_str() != serial)
            .map(|(_, &p)| p)
            .collect();
        let start = base.saturating_sub(27197);
        let mut chosen = base;
        for offset in 0..20u16 {
            let candidate = 27197 + ((start + offset) % 20);
            if !used.contains(&candidate) {
                chosen = candidate;
                break;
            }
        }
        ports.insert(serial.to_string(), chosen);
        pending.insert((mgr_ptr, serial.to_string()), now);
        chosen
    }
}
