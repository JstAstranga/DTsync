use std::sync::Arc;

use super::{emit_capture_status, resolve_serial_async, IpcContext, IpcMessage, UserEvent};

pub fn handle_capture_action(ctx: &IpcContext, action_norm: &str, msg: &IpcMessage) -> bool {
    match action_norm {
        "get_capture_status" => {
            emit_capture_status(ctx);
            true
        }
        "choose_capture_dir" => {
            let ctx_c = ctx.clone();
            ctx.rt_handle.spawn(async move {
                match ctx_c.capture.ensure_capture_dir(true).await {
                    Ok(Some(dir)) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Dossier de sauvegarde enregistré : {}",
                            dir.display()
                        )));
                    }
                    Ok(None) => {}
                    Err(e) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[ERROR] Impossible de choisir le dossier : {}",
                            e
                        )));
                    }
                }
                emit_capture_status(&ctx_c);
            });
            true
        }
        "open_capture_file" => {
            let status = ctx.capture.status_payload();
            if let Some(ref last_file) = status.last_screenshot_file {
                crate::capture::open_file_in_viewer(std::path::Path::new(last_file));
            } else if let Some(dir) = crate::capture::CaptureManager::get_saved_capture_dir() {
                crate::capture::open_folder_in_explorer(&dir);
            }
            true
        }
        "open_capture_dir" => {
            if let Some(dir) = crate::capture::CaptureManager::get_saved_capture_dir() {
                crate::capture::open_folder_in_explorer(&dir);
            } else {
                let ctx_c = ctx.clone();
                ctx.rt_handle.spawn(async move {
                    if let Ok(Some(dir)) = ctx_c.capture.ensure_capture_dir(true).await {
                        crate::capture::open_folder_in_explorer(&dir);
                    }
                    emit_capture_status(&ctx_c);
                });
            }
            true
        }
        "screenshot_clipboard" | "take_screenshot_clipboard" => {
            let ctx_c = ctx.clone();
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let target_slot = msg.slot;
            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&ctx_c.adb, &ctx_c.active_serial, explicit_ser).await;
                match ctx_c
                    .capture
                    .take_screenshot_to_clipboard(&ctx_c.adb, &serial, target_slot)
                    .await
                {
                    Ok(()) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(
                            "[SUCCESS] Capture copiée dans le presse-papiers (Ctrl+V).".into(),
                        ));
                    }
                    Err(e) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[ERROR] Capture presse-papiers impossible : {}",
                            e
                        )));
                    }
                }
            });
            true
        }
        "take_screenshot" => {
            let ctx_c = ctx.clone();
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let target_slot = msg.slot;
            let ask_folder = msg.ask_folder.unwrap_or(false);
            ctx.rt_handle.spawn(async move {
                let serial = resolve_serial_async(&ctx_c.adb, &ctx_c.active_serial, explicit_ser).await;
                match ctx_c
                    .capture
                    .take_screenshot(&ctx_c.adb, &serial, target_slot, ask_folder)
                    .await
                {
                    Ok(Some(path)) => {
                        let p_str = path.display().to_string();
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Capture d'écran enregistrée : {}",
                            p_str
                        )));
                        let _ = ctx_c.proxy.send_event(UserEvent::CaptureSaved {
                            path: p_str,
                            count: 1,
                        });
                    }
                    Ok(None) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(
                            "[INFO] Capture annulée (aucun dossier sélectionné).".into(),
                        ));
                    }
                    Err(e) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[ERROR] Capture impossible : {}",
                            e
                        )));
                    }
                }
                emit_capture_status(&ctx_c);
            });
            true
        }
        "take_team_screenshots" => {
            let ctx_c = ctx.clone();
            ctx.rt_handle.spawn(async move {
                let active_entries: Vec<(String, u32, u8)> = {
                    let procs = ctx_c
                        .scrcpy
                        .active_device_processes
                        .lock()
                        .unwrap_or_else(|p| p.into_inner());
                    procs
                        .iter()
                        .filter(|(_, pid)| crate::scrcpy::process::is_pid_alive(**pid))
                        .map(|((ser, uid), _)| {
                            let slot = ctx_c.scrcpy.get_account_slot_for_device(ser, *uid);
                            (ser.clone(), *uid, slot)
                        })
                        .collect()
                };
                if active_entries.is_empty() {
                    let _ = ctx_c.proxy.send_event(UserEvent::Log(
                        "[WARN] Aucune fenêtre active à capturer pour l'équipe.".into(),
                    ));
                    return;
                }
                // Ask or ensure the destination folder ONCE before capturing all slots
                let dir = match ctx_c.capture.ensure_capture_dir(false).await {
                    Ok(Some(d)) => d,
                    Ok(None) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(
                            "[INFO] Captures d'équipe annulées (aucun dossier sélectionné).".into(),
                        ));
                        return;
                    }
                    Err(e) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[ERROR] Dossier de capture inaccessible : {}",
                            e
                        )));
                        return;
                    }
                };
                let mut ok_count = 0usize;
                let mut last_path = String::new();
                for (ser, uid, slot) in active_entries {
                    let fallback_did = ctx_c
                        .scrcpy
                        .active_device_displays
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .get(&(ser.clone(), uid))
                        .copied();
                    if let Ok(path) = ctx_c
                        .capture
                        .take_screenshot_in_dir(&ctx_c.adb, &ser, Some(slot), &dir, fallback_did)
                        .await
                    {
                        ok_count += 1;
                        last_path = path.display().to_string();
                    }
                }
                if ok_count > 0 {
                    let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                        "[SUCCESS] {} capture(s) d'équipe enregistrée(s).",
                        ok_count
                    )));
                    let _ = ctx_c.proxy.send_event(UserEvent::CaptureSaved {
                        path: last_path,
                        count: ok_count,
                    });
                }
                emit_capture_status(&ctx_c);
            });
            true
        }
        "start_recording" | "stop_recording" | "toggle_recording" => {
            let ctx_c = ctx.clone();
            let explicit_ser = msg.device_serial.clone().or_else(|| msg.serial.clone());
            let ask_folder = msg.ask_folder.unwrap_or(false);
            let req_user_id = msg.user_id;
            let target_slot = msg.slot;
            let action = action_norm.to_string();
            ctx.rt_handle.spawn(async move {
                let want_stop = action == "stop_recording"
                    || (action == "toggle_recording" && ctx_c.capture.is_recording());
                if want_stop {
                    let cap_stop = ctx_c.capture.clone();
                    match tokio::task::spawn_blocking(move || cap_stop.stop_recording_result()).await {
                        Ok(Ok(Some(saved_file))) => {
                            let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                                "[SUCCESS] Vidéo enregistrée : {}",
                                saved_file
                            )));
                            let _ = ctx_c.proxy.send_event(UserEvent::CaptureSaved {
                                path: saved_file,
                                count: 1,
                            });
                        }
                        Ok(Ok(None)) => {}
                        Ok(Err(e)) => {
                            let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                                "[ERROR] Échec finalisation enregistrement vidéo : {}",
                                e
                            )));
                        }
                        Err(e) => {
                            let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                                "[ERROR] Erreur thread arrêt enregistrement : {}",
                                e
                            )));
                        }
                    }
                    emit_capture_status(&ctx_c);
                    return;
                }

                let serial = resolve_serial_async(&ctx_c.adb, &ctx_c.active_serial, explicit_ser).await;
                if serial.is_empty() {
                    let _ = ctx_c.proxy.send_event(UserEvent::Log(
                        "[WARN] Connectez un appareil avant de démarrer un enregistrement.".into(),
                    ));
                    emit_capture_status(&ctx_c);
                    return;
                }
                let target_display = req_user_id
                    .and_then(|uid| {
                        ctx_c
                            .scrcpy
                            .active_device_displays
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .get(&(serial.clone(), uid))
                            .copied()
                    })
                    .or_else(|| {
                        #[cfg(windows)]
                        {
                            let fg = unsafe {
                                windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow()
                            };
                            if !fg.is_null() {
                                let mut fg_pid = 0u32;
                                unsafe {
                                    windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
                                        fg,
                                        &mut fg_pid,
                                    );
                                }
                                let procs = ctx_c
                                    .scrcpy
                                    .active_device_processes
                                    .lock()
                                    .unwrap_or_else(|p| p.into_inner());
                                if let Some((key, _)) = procs
                                    .iter()
                                    .find(|((ser, _), pid)| ser == &serial && **pid == fg_pid)
                                {
                                    return ctx_c
                                        .scrcpy
                                        .active_device_displays
                                        .lock()
                                        .unwrap_or_else(|p| p.into_inner())
                                        .get(key)
                                        .copied();
                                }
                            }
                        }
                        None
                    });
                let has_pc_window =
                    crate::window::focus::find_window_for_capture(target_slot).is_some();
                let pc_rec_audio = ctx_c.capture.is_pc_rec_audio_enabled();
                let with_audio = if has_pc_window {
                    pc_rec_audio
                } else {
                    let comfort = ctx_c.scrcpy.get_comfort_options();
                    let has_active_session = ctx_c.scrcpy.has_any_active_instance_on_device(&serial)
                        || ctx_c.scrcpy.is_device_mirror_active(&serial);
                    comfort.audio_focus_mode != "off" && !has_active_session
                };
                let ctx_exit = ctx_c.clone();
                let on_exit = Arc::new(move || {
                    emit_capture_status(&ctx_exit);
                });
                match ctx_c
                    .capture
                    .start_recording_smart(
                        &ctx_c.scrcpy.scrcpy_path,
                        &ctx_c.adb,
                        &serial,
                        ask_folder,
                        target_display,
                        target_slot,
                        with_audio,
                        Some(on_exit),
                    )
                    .await
                {
                    Ok(Some(path)) => {
                        let is_pc = path
                            .extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("mp4"));
                        let mode_hint = if is_pc {
                            if with_audio {
                                "capture PC 60 FPS H.264 + audio du jeu (WASAPI AAC), 0 % charge tablette"
                            } else {
                                "capture PC 60 FPS H.264 (piste vidéo seule, sans audio PC, 0 % charge tablette)"
                            }
                        } else {
                            "flux direct tablette"
                        };
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[ACTION] Enregistrement vidéo démarré ({}) : {}",
                            mode_hint,
                            path.display()
                        )));
                    }
                    Ok(None) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(
                            "[INFO] Enregistrement annulé (aucun dossier sélectionné).".into(),
                        ));
                    }
                    Err(e) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[ERROR] Impossible d'enregistrer l'écran : {}",
                            e
                        )));
                    }
                }
                emit_capture_status(&ctx_c);
            });
            true
        }
        "set_pc_rec_audio" => {
            let enabled = msg
                .enabled
                .unwrap_or_else(|| !ctx.capture.is_pc_rec_audio_enabled());
            let _ = crate::window::save_app_setting(
                "dtsync_pc_rec_audio",
                if enabled { "true" } else { "false" },
            );
            ctx.capture.set_pc_rec_audio_enabled(enabled);
            let _ = ctx.proxy.send_event(UserEvent::Log(if enabled {
                "[SUCCESS] Audio du jeu (WASAPI AAC) activé pour les captures vidéo PC et Replay 30 s.".into()
            } else {
                "[INFO] Audio du jeu (WASAPI AAC) désactivé (piste vidéo seule).".into()
            }));
            emit_capture_status(ctx);
            true
        }
        "toggle_instant_replay" => {
            let enabled = msg
                .enabled
                .unwrap_or_else(|| !ctx.capture.is_instant_replay_enabled());
            ctx.capture.set_instant_replay_enabled(enabled);
            let _ = crate::window::save_app_setting(
                "dtsync_instant_replay",
                if enabled { "true" } else { "false" },
            );
            let _ = ctx.proxy.send_event(UserEvent::Log(if enabled {
                "[SUCCESS] Instant Replay 30 s activé (tampon RAM PC <= 64 Mo, 0 % charge tablette)."
                    .into()
            } else {
                "[INFO] Instant Replay 30 s désactivé (tampon RAM libéré).".into()
            }));
            emit_capture_status(ctx);
            true
        }
        "save_instant_replay" => {
            let ctx_c = ctx.clone();
            let ask_folder = msg.ask_folder.unwrap_or(false);
            ctx.rt_handle.spawn(async move {
                match ctx_c.capture.save_instant_replay(ask_folder).await {
                    Ok(Some((path, secs))) => {
                        let p_str = path.display().to_string();
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[SUCCESS] Clip Instant Replay (~{} s) enregistré : {}",
                            secs.max(1),
                            p_str
                        )));
                        let _ = ctx_c.proxy.send_event(UserEvent::CaptureSaved {
                            path: p_str,
                            count: 1,
                        });
                    }
                    Ok(None) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(
                            "[INFO] Sauvegarde du clip annulée (aucun dossier sélectionné).".into(),
                        ));
                    }
                    Err(e) => {
                        let _ = ctx_c.proxy.send_event(UserEvent::Log(format!(
                            "[WARN] Instant Replay : {}",
                            e
                        )));
                    }
                }
                emit_capture_status(&ctx_c);
            });
            true
        }
        _ => false,
    }
}
