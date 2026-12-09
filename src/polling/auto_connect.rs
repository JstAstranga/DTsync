use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tao::event_loop::EventLoopProxy;

use dtsync::adb::AdbClient;
use dtsync::ipc::UserEvent;
use dtsync::scrcpy::ScrcpyManager;

pub(super) fn spawn_auto_connect_pass(
    ac_flag: Arc<AtomicBool>,
    ac_paused: HashSet<String>,
    ac_connected: HashSet<String>,
    ac_scrcpy: ScrcpyManager,
    ac_adb: AdbClient,
    ac_proxy: EventLoopProxy<UserEvent>,
    ac_notify: Arc<tokio::sync::Notify>,
) {
    tokio::spawn(async move {
        struct ResetFlag(Arc<AtomicBool>);
        impl Drop for ResetFlag {
            fn drop(&mut self) {
                self.0.store(false, Ordering::Release);
            }
        }
        let _reset = ResetFlag(ac_flag);
        let saved_auto = dtsync::adb::wifi::load_saved_devices();
        let sem = Arc::new(tokio::sync::Semaphore::new(8));
        let mut ac_join = tokio::task::JoinSet::new();
        for dev in saved_auto {
            if !dev.auto_connect || !dtsync::adb::wifi::is_valid_ipv4(&dev.ip) {
                continue;
            }
            let ep = if dev.port != 0 {
                format!("{}:{}", dev.ip, dev.port)
            } else {
                format!("{}:5555", dev.ip)
            };
            if ac_connected.contains(&ep)
                || ac_connected.contains(&dev.ip)
                || ac_connected.contains(&dev.id)
                || (!dev.hw_serial.is_empty() && ac_connected.contains(&dev.hw_serial))
            {
                continue;
            }
            if ac_scrcpy.is_device_hidden(&ep)
                || ac_scrcpy.is_device_hidden(&dev.ip)
                || ac_paused.contains(&ep)
                || ac_paused.contains(&dev.id)
                || ac_paused.contains(&dev.ip)
            {
                continue;
            }
            let sem_c = sem.clone();
            let adb_c = ac_adb.clone();
            let proxy_c = ac_proxy.clone();
            let notify_c = ac_notify.clone();
            ac_join.spawn(async move {
                let _permit = sem_c.acquire_owned().await.ok();
                if let Ok(connected_ep) = adb_c.connect_wifi_endpoint(&ep).await {
                    if connected_ep != ep {
                        let (new_ip, new_port) = match connected_ep.split_once(':') {
                            Some((ip_s, p_s)) => {
                                (ip_s.to_string(), p_s.parse::<u16>().unwrap_or(5555))
                            }
                            None => (dev.ip.clone(), 5555),
                        };
                        let mut updated = dev.clone();
                        updated.id = connected_ep.clone();
                        updated.ip = new_ip;
                        updated.port = new_port;
                        updated.last_seen = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(dev.last_seen);
                        dtsync::adb::wifi::save_or_update_device(updated);
                        if let Ok(s_json) =
                            serde_json::to_string(&dtsync::adb::wifi::load_saved_devices())
                        {
                            let _ = proxy_c.send_event(UserEvent::SavedDevicesList(s_json));
                        }
                    }
                    let _ = proxy_c.send_event(UserEvent::Log(format!(
                        "[SUCCESS] Reconnexion Wi-Fi automatique : {}",
                        connected_ep
                    )));
                    notify_c.notify_one();
                }
            });
        }
        while ac_join.join_next().await.is_some() {}
    });
}

async fn check_latest_release_once(proxy: &EventLoopProxy<UserEvent>) {
    let Ok(curl_exe) = dtsync::storage::resolve_system32_exe_checked("curl.exe") else {
        return;
    };
    let mut cmd = tokio::process::Command::new(curl_exe);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    cmd.stdin(std::process::Stdio::null());
    cmd.kill_on_drop(true);
    cmd.args([
        "-fsSL",
        "--max-time",
        "5",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "User-Agent: DTSync",
        "https://api.github.com/repos/JstAstranga/DTsync/releases/latest",
    ]);
    if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(6), cmd.output()).await
        && out.status.success()
    {
        let body = String::from_utf8_lossy(&out.stdout);
        if let Some(update_json) = dtsync::ipc::workspace::parse_newer_github_release(
            &body,
            env!("CARGO_PKG_VERSION"),
        ) {
            let _ = proxy.send_event(UserEvent::UpdateAvailable(update_json));
        }
    }
}

pub fn spawn_update_checker(rt_handle: &tokio::runtime::Handle, proxy: EventLoopProxy<UserEvent>) {
    rt_handle.spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        check_latest_release_once(&proxy).await;

        let period = Duration::from_secs(21_600);
        let mut interval =
            tokio::time::interval_at(tokio::time::Instant::now() + period, period);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            check_latest_release_once(&proxy).await;
        }
    });
}
