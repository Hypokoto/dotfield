use super::*;

pub(super) fn render_audio_bluetooth_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();

    // 1. Audio Control Center Trigger
    let audio_card = Rectangle::new()
        .width(Parent)
        .height(84.0)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Row::new(vec![
                Box::new(
                    Column::new(vec![
                        Box::new(
                            Text::new("󰕾 PipeWire / WirePlumber Audio")
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new(
                                "Manage active playback endpoints and mic inputs via Control Center HUD.",
                            )
                            .size(typography::SECONDARY)
                            .color(tokens.text_muted)
                            .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(4.0)
                    .width(420.0),
                ),
                Box::new(
                    Rectangle::new()
                        .width(110.0)
                        .height(32.0)
                        .radius(radius::SM)
                        .fill(tokens.accent)
                        .cursor(Pointer)
                        .padding(pad_sym(12.0, 0.0))
                        .align_child(Align::Center, Align::Center)
                        .on_click(|_| {
                            crate::ui::control_center::toggle();
                        })
                        .child(
                            Text::new("Open HUD")
                                .size(typography::SECONDARY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_on_accent)
                                .font(&tokens.font_sans),
                        ),
                ),
            ])
            .justify(amane::SpaceBetween)
            .align(Align::Center)
            .width(Parent),
        );
    rows.push(Box::new(audio_card));

    // 2. Bluetooth Manager
    let bt_card = Rectangle::new()
        .width(Parent)
        .height(84.0)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Row::new(vec![
                Box::new(
                    Column::new(vec![
                        Box::new(
                            Text::new("󰂯 BlueZ Bluetooth Manager")
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new(
                                "Pair, disconnect, and monitor peripherals using Bluetooth manager.",
                            )
                            .size(typography::SECONDARY)
                            .color(tokens.text_muted)
                            .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(4.0)
                    .width(420.0),
                ),
                Box::new(
                    Rectangle::new()
                        .width(110.0)
                        .height(32.0)
                        .radius(radius::SM)
                        .fill(tokens.surface_elevated)
                        .border(1.0, tokens.border_specular)
                        .cursor(Pointer)
                        .padding(pad_sym(12.0, 0.0))
                        .align_child(Align::Center, Align::Center)
                        .on_click(|_| {
                            let _ = std::process::Command::new("sh")
                                .args(["-c", "which blueman-manager >/dev/null && blueman-manager &"])
                                .spawn();
                        })
                        .child(
                            Text::new("Pair Devices")
                                .size(typography::SECONDARY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                ),
            ])
            .justify(amane::SpaceBetween)
            .align(Align::Center)
            .width(Parent),
        );
    rows.push(Box::new(bt_card));

    Box::new(Column::new(rows).gap(12.0).width(Parent))
}

// ---------------------------------------------------------------------------
// 10. SYSTEM & POWER TAB
// ---------------------------------------------------------------------------

pub(super) fn render_system_power_tab(
    manifest: &crate::config::ShellManifest,
    tokens: &ThemeTokens,
) -> Box<dyn Widget> {
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    let telem = TelemetryService::read();

    // 1. Live System Telemetry Card
    let telem_card = Rectangle::new()
        .width(Parent)
        .height(100.0)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Column::new(vec![
                Box::new(
                    Text::new("Live System Telemetry")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(
                    Row::new(vec![
                        Box::new(
                            Text::new(format!("󰍛 CPU: {}%", telem.cpu_percent))
                                .size(typography::SECONDARY)
                                .weight(Weight::Medium)
                                .color(tokens.accent)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new(format!(
                                "• 󰘚 RAM: {}% ({}/{} MB)",
                                telem.mem_percent, telem.mem_used_mb, telem.mem_total_mb
                            ))
                            .size(typography::SECONDARY)
                            .color(tokens.text_secondary)
                            .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new(if telem.battery_present {
                                format!(
                                    "• 󰁹 Battery: {}%{}",
                                    telem.battery_percent.unwrap_or(0),
                                    if telem.battery_charging {
                                        " (Charging)"
                                    } else {
                                        ""
                                    }
                                )
                            } else {
                                "• 󰁹 AC Connected".to_string()
                            })
                            .size(typography::SECONDARY)
                            .color(tokens.text_muted)
                            .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(12.0),
                ),
            ])
            .gap(10.0),
        );
    rows.push(Box::new(telem_card));

    // 2. Idle Inactivity Timeout Presets
    let timeouts = &[
        (300, "5 min"),
        (600, "10 min"),
        (900, "15 min"),
        (1800, "30 min"),
    ];
    let cur_to = manifest.osd.timeout_ms / 1000;
    let mut to_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &(to_sec, label) in timeouts {
        let is_cur = cur_to == to_sec;
        let btn = Rectangle::new()
            .width(155.5)
            .height(30.0)
            .radius(radius::SM)
            .fill(if is_cur {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(
                1.0,
                if is_cur {
                    tokens.accent
                } else {
                    tokens.border_specular
                },
            )
            .cursor(Pointer)
            .padding(pad_sym(8.0, 0.0))
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                let _ = ConfigService::update_and_save(|m| {
                    m.osd.timeout_ms = to_sec * 1000;
                });
            })
            .child(
                Text::new(label)
                    .size(typography::SECONDARY)
                    .weight(if is_cur {
                        Weight::SemiBold
                    } else {
                        Weight::Regular
                    })
                    .color(if is_cur {
                        tokens.accent
                    } else {
                        tokens.text_secondary
                    })
                    .font(&tokens.font_sans),
            );
        to_buttons.push(Box::new(btn));
    }

    let to_card = Rectangle::new()
        .width(Parent)
        .height(90.0)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Column::new(vec![
                Box::new(
                    Text::new("Screen Idle Lock & Sleep Timeout")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(Row::new(to_buttons).gap(spacing::GAP_SM)),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(to_card));

    // 3. Power Session Actions
    let power_card = Rectangle::new()
        .width(Parent)
        .height(84.0)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Row::new(vec![
                Box::new(
                    Column::new(vec![
                        Box::new(
                            Text::new("󰐥 Power & Session Management")
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new("Lock session, restart, or power off system via Powermenu.")
                                .size(typography::SECONDARY)
                                .color(tokens.text_muted)
                                .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(4.0)
                    .width(420.0),
                ),
                Box::new(
                    Rectangle::new()
                        .width(130.0)
                        .height(32.0)
                        .radius(radius::SM)
                        .fill(tokens.accent)
                        .cursor(Pointer)
                        .padding(pad_sym(12.0, 0.0))
                        .align_child(Align::Center, Align::Center)
                        .on_click(|_| {
                            crate::ui::powermenu::toggle();
                        })
                        .child(
                            Text::new("Open Powermenu")
                                .size(typography::SECONDARY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_on_accent)
                                .font(&tokens.font_sans),
                        ),
                ),
            ])
            .justify(amane::SpaceBetween)
            .align(Align::Center)
            .width(Parent),
        );
    rows.push(Box::new(power_card));

    // 4. Power Profile (powerprofilesctl)
    let cur_profile = SettingsService::read().power_profile.clone();
    let profiles: &[(&str, &str)] = &[
        ("performance", "󱐋 Performance"),
        ("balanced", "󰔏 Balanced"),
        ("power-saver", "󰌪 Power Saver"),
    ];
    let mut profile_buttons: Vec<Box<dyn Widget>> = Vec::new();
    for &(val, lbl) in profiles {
        let is_cur = cur_profile == val;
        let btn = Rectangle::new()
            .width(200.0)
            .height(32.0)
            .radius(radius::SM)
            .fill(if is_cur {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(
                1.0,
                if is_cur {
                    tokens.accent
                } else {
                    tokens.border_specular
                },
            )
            .cursor(Pointer)
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                set_power_profile(val);
            })
            .child(
                Text::new(lbl)
                    .size(typography::SECONDARY)
                    .weight(if is_cur {
                        Weight::SemiBold
                    } else {
                        Weight::Regular
                    })
                    .color(if is_cur {
                        tokens.accent
                    } else {
                        tokens.text_primary
                    })
                    .font(&tokens.font_sans),
            );
        profile_buttons.push(Box::new(btn));
    }
    let (profile_grid, profile_grid_h) = adaptive_grid(profile_buttons, 3, 32.0, 8.0);

    let profile_card = Rectangle::new()
        .width(Parent)
        .height(74.0 + profile_grid_h)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Column::new(vec![
                Box::new(
                    Text::new("Power Profile (powerprofilesctl)")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(
                    Text::new("Switch CPU/GPU power management profile for this session")
                        .size(typography::SECONDARY)
                        .color(tokens.text_muted)
                        .font(&tokens.font_sans),
                ),
                profile_grid,
            ])
            .gap(8.0),
        );
    rows.push(Box::new(profile_card));

    // 5. Shell Management: Restart Shell + Reset All Overrides
    let shell_mgmt_card = Rectangle::new()
        .width(Parent)
        .height(84.0)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Column::new(vec![
                Box::new(
                    Text::new("Shell Management")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(
                    Row::new(vec![
                        Box::new(
                            Rectangle::new()
                                .width(160.0)
                                .height(32.0)
                                .radius(radius::SM)
                                .fill(tokens.accent)
                                .cursor(Pointer)
                                .align_child(Align::Center, Align::Center)
                                .on_click(|_| {
                                    if let Err(err) = std::process::Command::new("systemctl")
                                        .args(["--user", "restart", "amane.service"])
                                        .spawn()
                                    {
                                        SettingsService::write().status_message =
                                            Some((format!("Restart failed: {err}"), true));
                                        amane::request_frame();
                                    }
                                })
                                .child(
                                    Text::new("Restart Amane Shell")
                                        .size(typography::CAPTION)
                                        .weight(Weight::SemiBold)
                                        .color(tokens.text_on_accent)
                                        .font(&tokens.font_sans),
                                ),
                        ),
                        Box::new(
                            Rectangle::new()
                                .width(170.0)
                                .height(32.0)
                                .radius(radius::SM)
                                .fill(tokens.danger)
                                .cursor(Pointer)
                                .align_child(Align::Center, Align::Center)
                                .on_click(|_| {
                                    // Clear 99-amane-settings.kdl (same path logic as NiriConfigService)
                                    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
                                    let dotfield_path = std::path::PathBuf::from(&home)
                                        .join("dev/projects/dotfield/compositor/niri/conf.d/99-amane-settings.kdl");
                                    let settings_path = if dotfield_path.exists() {
                                        dotfield_path
                                    } else {
                                        std::path::PathBuf::from(&home)
                                            .join(".config/niri/conf.d/99-amane-settings.kdl")
                                    };
                                    let res = std::fs::write(&settings_path, "")
                                        .map_err(|e| format!("Failed clearing Niri overrides: {e}"))
                                        .and_then(|()| {
                                            ConfigService::update_and_save(|m| {
                                                *m = crate::config::ShellManifest::default();
                                            })
                                            .map_err(|e| format!("Failed resetting shell.toml: {e}"))
                                        })
                                        .and_then(|()| {
                                            NiriConfigService::update_and_validate(|s| {
                                                *s = Default::default();
                                            })
                                            .map_err(|e| format!("Failed resetting Niri state: {e}"))
                                        });
                                    let mut svc = SettingsService::write();
                                    svc.status_message = match res {
                                        Ok(()) => Some((
                                            "All overrides reset to defaults".to_string(),
                                            false,
                                        )),
                                        Err(err) => Some((err, true)),
                                    };
                                })
                                .child(
                                    Text::new("Reset All Overrides")
                                        .size(typography::CAPTION)
                                        .weight(Weight::SemiBold)
                                        .color(tokens.text_on_accent)
                                        .font(&tokens.font_sans),
                                ),
                        ),
                    ])
                    .gap(12.0),
                ),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(shell_mgmt_card));

    Box::new(Column::new(rows).gap(12.0).width(Parent))
}
