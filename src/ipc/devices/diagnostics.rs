use super::super::{resolve_serial_async, IpcContext, IpcMessage, UserEvent};

#[derive(serde::Serialize)]
struct DiagnosticCheckItem {
    label: String,
    status: String,
    detail: String,
}

#[derive(serde::Serialize)]
struct DiagnosticReport {
    summary: String,
    level: String,
    checks: Vec<DiagnosticCheckItem>,
}

pub(super) fn handle(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    if action_norm != "run_hardware_diagnostic" {
        return false;
    }
    let ctx_c = ctx.clone();
    let explicit_ser = super::msg_serial(msg);
    ctx.rt_handle.spawn(async move {
        let (devs, statuses) = ctx_c
            .adb
            .list_devices_and_statuses_async()
            .await
            .unwrap_or_default();
        let serial = resolve_serial_async(&ctx_c.adb, &ctx_c.active_serial, explicit_ser).await;

        let mut checks = Vec::new();
        let mut worst = "ok";

        if devs.is_empty() {
            worst = if statuses.iter().any(|(_, st)| st == "unauthorized") {
                "warn"
            } else {
                "err"
            };
            let detail = if statuses.iter().any(|(_, st)| st == "unauthorized") {
                "Appareil branché mais en attente d'autorisation sur l'écran Android.".to_string()
            } else {
                "Aucun câble USB ou session Wi-Fi détectée.".to_string()
            };
            checks.push(DiagnosticCheckItem {
                label: "Liaison appareil".to_string(),
                status: worst.to_string(),
                detail,
            });
        } else {
            let info = ctx_c.adb.get_device_info(&serial).await;
            let vitals = ctx_c.adb.get_vitals(&serial).await;

            let is_wifi = super::is_wifi_serial(&serial) || serial.contains('.');
            let link_status = if is_wifi {
                if vitals.latency_ms.unwrap_or(0) > 25 {
                    worst = "warn";
                    "warn"
                } else {
                    "ok"
                }
            } else if info.connection_type.contains("2.0") {
                worst = "warn";
                "warn"
            } else {
                "ok"
            };
            checks.push(DiagnosticCheckItem {
                label: "Connexion & Débit".to_string(),
                status: link_status.to_string(),
                detail: format!(
                    "{} · Latence {}",
                    info.connection_type,
                    vitals
                        .latency_ms
                        .map(|l| format!("{} ms", l))
                        .unwrap_or_else(|| "--".to_string())
                ),
            });

            let temp = vitals.temperature_c.unwrap_or(0.0);
            let therm_status = if temp >= 41.0 {
                worst = "warn";
                "warn"
            } else {
                "ok"
            };
            checks.push(DiagnosticCheckItem {
                label: "Température & Batterie".to_string(),
                status: therm_status.to_string(),
                detail: format!(
                    "{} · Batterie {}{}",
                    if temp > 0.0 {
                        format!("{:.1} °C", temp)
                    } else {
                        "-- °C".to_string()
                    },
                    vitals
                        .battery_percent
                        .map(|b| format!("{}%", b))
                        .unwrap_or_else(|| "--".to_string()),
                    if temp >= 40.0 {
                        " (Pensez au Bypass 80% et à éteindre la dalle)"
                    } else {
                        ""
                    }
                ),
            });

            if info.manufacturer.to_lowercase().contains("xiaomi")
                || info.manufacturer.to_lowercase().contains("poco")
                || info.manufacturer.to_lowercase().contains("redmi")
            {
                checks.push(DiagnosticCheckItem {
                    label: "Réglage Xiaomi / HyperOS".to_string(),
                    status: "ok".to_string(),
                    detail: "Pensez à laisser « Débogage USB (paramètres de sécurité) » activé pour que les clics souris passent.".to_string(),
                });
            }
        }

        let active_count = ctx_c
            .scrcpy
            .active_device_processes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .len();
        checks.push(DiagnosticCheckItem {
            label: "Sessions ouvertes".to_string(),
            status: "ok".to_string(),
            detail: format!("{} fenêtre(s) de jeu active(s)", active_count),
        });

        let summary = match worst {
            "ok" => "Système prêt pour jouer dans de bonnes conditions.",
            "warn" => "Quelques points à surveiller ci-dessous.",
            _ => "Aucun appareil prêt : vérifiez le câble ou le Wi-Fi.",
        }
        .to_string();

        let report = DiagnosticReport {
            summary,
            level: worst.to_string(),
            checks,
        };
        if let Ok(json) = serde_json::to_string(&report) {
            let _ = ctx_c.proxy.send_event(UserEvent::DiagnosticResult(json));
        }
    });
    true
}

pub async fn check_usb_debug_status(adb_ref: &crate::adb::AdbClient) -> super::super::UsbDebugStatus {
    let (ready_devs, statuses) = adb_ref
        .list_devices_and_statuses_async()
        .await
        .unwrap_or_default();

    if let Some(usb_dev) = ready_devs.iter().find(|d| super::is_usb_serial(&d.serial)) {
        let model = if usb_dev.model.is_empty() {
            usb_dev.serial.clone()
        } else {
            usb_dev.model.clone()
        };
        let wifi_serial = ready_devs
            .iter()
            .find(|d| !super::is_usb_serial(&d.serial))
            .map(|d| d.serial.clone())
            .unwrap_or_default();
        return super::super::UsbDebugStatus {
            state: "usb_ready".to_string(),
            model: model.clone(),
            usb_serial: usb_dev.serial.clone(),
            wifi_serial,
            detail: format!("Débogage USB activé et prêt sur {}.", model),
        };
    }

    if let Some((ser, _)) = statuses
        .iter()
        .find(|(s, st)| super::is_usb_serial(s) && st == "unauthorized")
    {
        return super::super::UsbDebugStatus {
            state: "unauthorized".to_string(),
            model: String::new(),
            usb_serial: ser.clone(),
            wifi_serial: String::new(),
            detail: "Câble USB détecté : déverrouillez l'écran de votre appareil et acceptez « Toujours autoriser depuis cet ordinateur ».".to_string(),
        };
    }

    if let Some((ser, _)) = statuses
        .iter()
        .find(|(s, st)| super::is_usb_serial(s) && st == "offline")
    {
        return super::super::UsbDebugStatus {
            state: "offline".to_string(),
            model: String::new(),
            usb_serial: ser.clone(),
            wifi_serial: String::new(),
            detail: "Câble détecté mais connexion USB hors ligne : débranchez puis rebranchez le câble sur un autre port.".to_string(),
        };
    }

    if let Some(wifi_dev) = ready_devs.iter().find(|d| !super::is_usb_serial(&d.serial)) {
        let model = if wifi_dev.model.is_empty() {
            wifi_dev.serial.clone()
        } else {
            wifi_dev.model.clone()
        };
        return super::super::UsbDebugStatus {
            state: "wifi_only".to_string(),
            model: model.clone(),
            usb_serial: String::new(),
            wifi_serial: wifi_dev.serial.clone(),
            detail: format!("Connecté en Wi-Fi ({}) sans câble USB branché.", model),
        };
    }

    super::super::UsbDebugStatus {
        state: "not_detected".to_string(),
        model: String::new(),
        usb_serial: String::new(),
        wifi_serial: String::new(),
        detail: "Débogage USB non activé ou aucun câble data détecté.".to_string(),
    }
}
