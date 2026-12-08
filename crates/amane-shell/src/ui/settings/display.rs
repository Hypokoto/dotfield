use super::*;

pub(super) fn render_display_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();

    // 1. Safe Mode Warning Banner (if countdown active)
    let safe_mode = DisplayTopologyService::read().pending_safe_mode().cloned();
    if let Some(safe) = safe_mode {
        let warning_card = Rectangle::new()
            .width(Parent)
            .height(72.0)
            .radius(radius::MD)
            .fill(Color::rgba(240, 60, 60, 40))
            .border(1.5, Color::rgba(240, 80, 80, 200))
            .padding(pad_all(12.0))
            .child(
                Row::new(vec![
                    Box::new(
                        Column::new(vec![
                            Box::new(
                                Text::new(format!(
                                    "󰀦 Display settings applied to {} — Reverting in {}s",
                                    safe.output_name, safe.remaining_secs
                                ))
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(Color::rgb(255, 200, 200))
                                .font(&tokens.font_sans),
                            ),
                            Box::new(
                                Text::new(
                                    "Confirm to keep new resolution and refresh rate, or revert now.",
                                )
                                .size(typography::SECONDARY)
                                .color(tokens.text_muted)
                                .font(&tokens.font_sans),
                            ),
                        ])
                        .gap(4.0)
                        .width(360.0),
                    ),
                    Box::new(
                        Row::new(vec![
                            Box::new(
                                Rectangle::new()
                                    .width(92.0)
                                    .height(34.0)
                                    .radius(radius::SM)
                                    .fill(tokens.accent)
                                    .cursor(Pointer)
                                    .padding(pad_sym(12.0, 0.0))
                                    .align_child(Align::Center, Align::Center)
                                    .on_click(|_| {
                                        DisplayTopologyService::confirm_safe_mode();
                                    })
                                    .child(
                                        Text::new("Keep")
                                            .size(typography::SECONDARY)
                                            .weight(Weight::SemiBold)
                                            .color(tokens.text_on_accent)
                                            .font(&tokens.font_sans),
                                    ),
                            ),
                            Box::new(
                                Rectangle::new()
                                    .width(92.0)
                                    .height(34.0)
                                    .radius(radius::SM)
                                    .fill(tokens.surface)
                                    .border(1.0, tokens.border_specular)
                                    .cursor(Pointer)
                                    .padding(pad_sym(12.0, 0.0))
                                    .align_child(Align::Center, Align::Center)
                                    .on_click(|_| {
                                        DisplayTopologyService::revert_safe_mode();
                                    })
                                    .child(
                                        Text::new("Revert")
                                            .size(typography::SECONDARY)
                                            .weight(Weight::SemiBold)
                                            .color(tokens.text_primary)
                                            .font(&tokens.font_sans),
                                    ),
                            ),
                        ])
                        .gap(8.0)
                        .align(Align::Center),
                    ),
                ])
                .justify(amane::SpaceBetween)
                .align(Align::Center)
                .width(Parent),
            );
        rows.push(Box::new(warning_card));
    }

    // 2. Connected Outputs Row (Displays Canvas)
    let display_svc = DisplayTopologyService::read();
    let selected_name = display_svc.selected_output.clone();
    let outputs = display_svc.outputs.clone();
    drop(display_svc);

    let mut output_cards: Vec<Box<dyn Widget>> = Vec::new();
    for out in &outputs {
        let is_selected = out.name == selected_name;
        let border_color = if is_selected {
            tokens.accent
        } else {
            tokens.border_specular
        };
        let bg_color = if is_selected {
            tokens.surface_elevated
        } else {
            tokens.surface
        };
        let out_name = out.name.clone();

        let card = Rectangle::new()
            .width(180.0)
            .height(110.0)
            .radius(radius::MD)
            .fill(bg_color)
            .border(if is_selected { 2.0 } else { 1.0 }, border_color)
            .cursor(Pointer)
            .padding(pad_all(12.0))
            .on_click(move |_| {
                DisplayTopologyService::select_output(&out_name);
            })
            .child(
                Column::new(vec![
                    Box::new(
                        Row::new(vec![
                            Box::new(
                                Text::new("󰍹")
                                    .size(16.0)
                                    .color(if is_selected {
                                        tokens.accent
                                    } else {
                                        tokens.text_muted
                                    })
                                    .font(&tokens.font_mono)
                                    .tight(),
                            ),
                            Box::new(
                                Text::new(&out.name)
                                    .size(typography::BODY)
                                    .weight(Weight::SemiBold)
                                    .color(tokens.text_primary)
                                    .font(&tokens.font_sans),
                            ),
                        ])
                        .gap(6.0)
                        .align(Align::Center),
                    ),
                    Box::new(
                        Text::new(format!("{} {}", out.make, out.model))
                            .size(typography::CAPTION)
                            .color(tokens.text_muted)
                            .font(&tokens.font_sans),
                    ),
                    Box::new(
                        Text::new(format!(
                            "{}×{} @ {:.0}Hz",
                            out.width, out.height, out.refresh_hz
                        ))
                        .size(typography::SECONDARY)
                        .weight(Weight::Medium)
                        .color(if is_selected {
                            tokens.accent
                        } else {
                            tokens.text_secondary
                        })
                        .font(&tokens.font_sans),
                    ),
                    Box::new(
                        Text::new(format!(
                            "Scale: {:.2}× | VRR: {}",
                            out.scale,
                            if out.vrr_enabled { "On" } else { "Off" }
                        ))
                        .size(typography::CAPTION)
                        .color(tokens.text_muted)
                        .font(&tokens.font_sans),
                    ),
                ])
                .gap(4.0)
                .width(Parent),
            );
        output_cards.push(Box::new(card));
    }

    if output_cards.is_empty() {
        let empty = Rectangle::new()
            .width(Parent)
            .height(80.0)
            .radius(radius::MD)
            .fill(tokens.surface)
            .border(1.0, tokens.border_specular)
            .padding(pad_all(20.0))
            .align_child(Align::Start, Align::Center)
            .child(
                Text::new("No active displays detected via Niri IPC")
                    .size(typography::BODY)
                    .color(tokens.text_muted)
                    .font(&tokens.font_sans),
            );
        rows.push(Box::new(empty));
    } else {
        rows.push(Box::new(Row::new(output_cards).gap(12.0)));
    }

    // 3. Selected Display Settings (Resolution, Refresh, Scaling, VRR)
    let cur_out = outputs.iter().find(|o| o.name == selected_name).cloned();
    if let Some(cur) = cur_out {
        // Mode & Refresh Rate selection (3-column grid so buttons never overflow card bounds)
        let mut mode_pills: Vec<Box<dyn Widget>> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for m in &cur.modes {
            let key = (m.width, m.height, m.refresh_hz.round() as u32);
            if seen.insert(key) && mode_pills.len() < 6 {
                let is_cur = cur.width == m.width && (cur.refresh_hz - m.refresh_hz).abs() < 1.0;
                let sel_out = cur.name.clone();
                let mw = m.width;
                let mh = m.height;
                let mhz = m.refresh_hz;

                let pill = Rectangle::new()
                    .width(210.0)
                    .height(34.0)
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
                        DisplayTopologyService::apply_mode(&sel_out, mw, mh, Some(mhz));
                    })
                    .child(
                        Text::new(format!("{}×{} @ {:.0}Hz", m.width, m.height, m.refresh_hz))
                            .size(typography::CAPTION)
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
                mode_pills.push(Box::new(pill));
            }
        }

        let mut mode_rows: Vec<Box<dyn Widget>> = Vec::new();
        let mut mode_iter = mode_pills.into_iter();
        loop {
            let chunk: Vec<Box<dyn Widget>> = mode_iter.by_ref().take(3).collect();
            if chunk.is_empty() {
                break;
            }
            mode_rows.push(Box::new(Row::new(chunk).gap(8.0)));
        }
        let mode_row_count = mode_rows.len().max(1);
        let mode_card_h =
            74.0 + (mode_row_count as f32 * 34.0) + (mode_row_count.saturating_sub(1) as f32 * 8.0);

        let mode_card = Rectangle::new()
            .width(Parent)
            .height(mode_card_h)
            .radius(radius::MD)
            .fill(tokens.surface)
            .border(1.0, tokens.border_specular)
            .padding(pad_all(14.0))
            .child(
                Column::new(vec![
                    Box::new(
                        Text::new(format!("Resolution & Refresh Rate ({})", cur.name))
                            .size(typography::BODY)
                            .weight(Weight::SemiBold)
                            .color(tokens.text_primary)
                            .font(&tokens.font_sans),
                    ),
                    Box::new(
                        Text::new("Selecting a new mode triggers a 12s safe mode rollback timer")
                            .size(typography::SECONDARY)
                            .color(tokens.text_muted)
                            .font(&tokens.font_sans),
                    ),
                    Box::new(Column::new(mode_rows).gap(8.0)),
                ])
                .gap(8.0),
            );
        rows.push(Box::new(mode_card));

        // Display Scaling
        let scales: &[f64] = &[1.0, 1.25, 1.5, 1.75, 2.0];
        let mut scale_buttons: Vec<Box<dyn Widget>> = Vec::new();
        for &s in scales {
            let is_cur = (cur.scale - s).abs() < 0.05;
            let sel_out = cur.name.clone();
            let btn = Rectangle::new()
                .width(122.8)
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
                .padding(pad_sym(8.0, 0.0))
                .align_child(Align::Center, Align::Center)
                .on_click(move |_| {
                    DisplayTopologyService::apply_scale(&sel_out, s);
                })
                .child(
                    Text::new(format!("{:.2}×", s))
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
            scale_buttons.push(Box::new(btn));
        }

        let (scale_grid, scale_grid_h) = adaptive_grid(scale_buttons, 5, 32.0, 8.0);
        let scale_card = Rectangle::new()
            .width(Parent)
            .height(74.0 + scale_grid_h)
            .radius(radius::MD)
            .fill(tokens.surface)
            .border(1.0, tokens.border_specular)
            .padding(pad_all(14.0))
            .child(
                Column::new(vec![
                    Box::new(
                        Text::new("Display Scaling")
                            .size(typography::BODY)
                            .weight(Weight::SemiBold)
                            .color(tokens.text_primary)
                            .font(&tokens.font_sans),
                    ),
                    Box::new(
                        Text::new("Fractional and integer scaling applied live via Niri IPC")
                            .size(typography::SECONDARY)
                            .color(tokens.text_muted)
                            .font(&tokens.font_sans),
                    ),
                    scale_grid,
                ])
                .gap(8.0),
            );
        rows.push(Box::new(scale_card));

        // VRR / Adaptive Sync
        let sel_out = cur.name.clone();
        let vrr_on = cur.vrr_enabled;
        let vrr_card = Rectangle::new()
            .width(Parent)
            .height(72.0)
            .radius(radius::MD)
            .fill(tokens.surface)
            .border(1.0, tokens.border_specular)
            .padding(pad_all(14.0))
            .child(
                Row::new(vec![
                    Box::new(
                        Column::new(vec![
                            Box::new(
                                Text::new("Variable Refresh Rate (VRR / FreeSync)")
                                    .size(typography::BODY)
                                    .weight(Weight::SemiBold)
                                    .color(tokens.text_primary)
                                    .font(&tokens.font_sans),
                            ),
                            Box::new(
                                Text::new(if cur.vrr_supported {
                                    "Dynamic refresh rate pacing to prevent screen tearing"
                                } else {
                                    "VRR unsupported or unadvertised on this display connection"
                                })
                                .size(typography::SECONDARY)
                                .color(tokens.text_muted)
                                .font(&tokens.font_sans),
                            ),
                        ])
                        .gap(4.0)
                        .width(550.0),
                    ),
                    Box::new(components::pill_switch(vrr_on, tokens, move || {
                        DisplayTopologyService::apply_vrr(&sel_out, !vrr_on);
                    })),
                ])
                .justify(amane::SpaceBetween)
                .align(Align::Center)
                .width(Parent),
            );
        rows.push(Box::new(vrr_card));

        // Display Rotation / Transform
        let transforms: &[(&str, &str)] = &[
            ("Normal", "0°"),
            ("90", "90°"),
            ("180", "180°"),
            ("270", "270°"),
        ];
        let mut rot_buttons: Vec<Box<dyn Widget>> = Vec::new();
        for &(val, lbl) in transforms {
            let is_cur = cur.transform
                == format!(
                    "{:?}",
                    crate::services::display::parse_transform(val)
                        .unwrap_or(niri_ipc::Transform::Normal)
                );
            let sel_out = cur.name.clone();
            let val_owned = val.to_string();
            let btn = Rectangle::new()
                .width(155.5)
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
                .padding(pad_sym(8.0, 0.0))
                .align_child(Align::Center, Align::Center)
                .on_click(move |_| {
                    DisplayTopologyService::apply_transform(&sel_out, &val_owned);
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
            rot_buttons.push(Box::new(btn));
        }
        let (rot_grid, rot_grid_h) = adaptive_grid(rot_buttons, 4, 32.0, 8.0);

        // Position Nudge buttons
        let nudge_dirs: &[(&str, i32, i32)] =
            &[("←", -80, 0), ("↑", 0, -80), ("↓", 0, 80), ("→", 80, 0)];
        let mut nudge_buttons: Vec<Box<dyn Widget>> = Vec::new();
        for &(arrow, dx, dy) in nudge_dirs {
            let sel_out = cur.name.clone();
            let cx = cur.pos_x;
            let cy = cur.pos_y;
            let btn = Rectangle::new()
                .width(80.0)
                .height(32.0)
                .radius(radius::SM)
                .fill(tokens.surface_elevated)
                .border(1.0, tokens.border_specular)
                .cursor(Pointer)
                .align_child(Align::Center, Align::Center)
                .on_click(move |_| {
                    DisplayTopologyService::apply_position(&sel_out, cx + dx, cy + dy);
                })
                .child(
                    Text::new(arrow)
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                );
            nudge_buttons.push(Box::new(btn));
        }

        let rot_card = Rectangle::new()
            .width(Parent)
            .height(130.0 + rot_grid_h)
            .radius(radius::MD)
            .fill(tokens.surface)
            .border(1.0, tokens.border_specular)
            .padding(pad_all(14.0))
            .child(
                Column::new(vec![
                    Box::new(
                        Text::new("Display Rotation & Position")
                            .size(typography::BODY)
                            .weight(Weight::SemiBold)
                            .color(tokens.text_primary)
                            .font(&tokens.font_sans),
                    ),
                    Box::new(
                        Text::new(format!(
                            "Current: {} — Position: ({}, {})",
                            cur.transform, cur.pos_x, cur.pos_y
                        ))
                        .size(typography::SECONDARY)
                        .color(tokens.text_muted)
                        .font(&tokens.font_sans),
                    ),
                    rot_grid,
                    Box::new(
                        Text::new("Position Nudge (±80px)")
                            .size(typography::CAPTION)
                            .weight(Weight::Medium)
                            .color(tokens.text_secondary)
                            .font(&tokens.font_sans),
                    ),
                    Box::new(Row::new(nudge_buttons).gap(8.0)),
                ])
                .gap(8.0),
            );
        rows.push(Box::new(rot_card));
    }

    // 4. Night Light Controls (wlsunset)
    let nl_enabled = NightLightService::is_active();
    let nl_temp = NightLightService::current_temp();
    let manifest = ConfigService::read().manifest.clone();
    let nl_mode = manifest.night_light.mode;

    let temps: &[(u32, &str)] = &[
        (2500, "2500K Deep"),
        (3500, "3500K Candle"),
        (4000, "4000K Warm"),
        (4500, "4500K Soft"),
        (5500, "5500K Neutral"),
        (6500, "6500K Daylight"),
    ];

    let mut temp_buttons: Vec<Box<dyn Widget>> = Vec::new();
    for &(t, lbl) in temps {
        let is_cur = nl_temp == t;
        let btn = Rectangle::new()
            .width(155.5)
            .height(34.0)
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
                NightLightService::set_temperature(t);
            })
            .child(
                Text::new(lbl)
                    .size(typography::CAPTION)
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
        temp_buttons.push(Box::new(btn));
    }
    let (temp_grid, temp_grid_h) = adaptive_grid(temp_buttons, 3, 34.0, 8.0);

    // Mode toggle: Manual vs Schedule
    let is_schedule = nl_mode == crate::config::NightLightMode::Schedule;
    let mut mode_buttons: Vec<Box<dyn Widget>> = Vec::new();
    for &(mode_val, mode_lbl) in &[
        (crate::config::NightLightMode::Manual, "Manual"),
        (crate::config::NightLightMode::Schedule, "Schedule"),
    ] {
        let is_cur = nl_mode == mode_val;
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
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                let _ = ConfigService::update_and_save(|m| {
                    m.night_light.mode = mode_val;
                });
                if mode_val == crate::config::NightLightMode::Schedule {
                    let svc = SettingsService::read();
                    let sr = svc.sunrise_draft.clone();
                    let ss = svc.sunset_draft.clone();
                    drop(svc);
                    TextInput::set_text("nl-sunrise-input", &sr);
                    TextInput::set_text("nl-sunset-input", &ss);
                }
                NightLightService::sync_with_manifest();
                amane::request_frame();
            })
            .child(
                Text::new(mode_lbl)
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
        mode_buttons.push(Box::new(btn));
    }

    // Build schedule row (sunrise/sunset inputs + apply button) — only shown in schedule mode
    let mut nl_col_children: Vec<Box<dyn Widget>> = vec![
        Box::new(
            Row::new(vec![
                Box::new(
                    Column::new(vec![
                        Box::new(
                            Text::new("Night Light (wlsunset)")
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new(format!(
                                "Filters blue light to reduce eye strain — Mode: {}",
                                match nl_mode {
                                    crate::config::NightLightMode::Schedule => "Schedule",
                                    crate::config::NightLightMode::Location => "Automatic (Sunset)",
                                    crate::config::NightLightMode::Manual => "Manual",
                                }
                            ))
                            .size(typography::SECONDARY)
                            .color(tokens.text_muted)
                            .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(4.0)
                    .width(550.0),
                ),
                Box::new(components::pill_switch(nl_enabled, tokens, || {
                    NightLightService::toggle();
                })),
            ])
            .justify(amane::SpaceBetween)
            .align(Align::Center)
            .width(Parent),
        ),
        Box::new(
            Text::new("Target Color Temperature")
                .size(typography::CAPTION)
                .weight(Weight::Medium)
                .color(tokens.text_secondary)
                .font(&tokens.font_sans),
        ),
        temp_grid,
        Box::new(
            Text::new("Schedule Mode")
                .size(typography::CAPTION)
                .weight(Weight::Medium)
                .color(tokens.text_secondary)
                .font(&tokens.font_sans),
        ),
        Box::new(Row::new(mode_buttons).gap(8.0)),
    ];

    let mut nl_card_h = 74.0 + temp_grid_h + 30.0 + 46.0 + 32.0;

    if is_schedule {
        let schedule_row = Row::new(vec![
            Box::new(
                Column::new(vec![
                    Box::new(
                        Text::new("Sunrise")
                            .size(typography::CAPTION)
                            .color(tokens.text_secondary)
                            .font(&tokens.font_sans),
                    ),
                    Box::new(
                        TextInput::new("nl-sunrise-input")
                            .placeholder("06:30")
                            .width(Parent)
                            .size(typography::SECONDARY)
                            .color(tokens.text_primary)
                            .on_change(|val| {
                                SettingsService::write().sunrise_draft = val;
                            }),
                    ),
                ])
                .gap(4.0)
                .width(120.0),
            ),
            Box::new(
                Column::new(vec![
                    Box::new(
                        Text::new("Sunset")
                            .size(typography::CAPTION)
                            .color(tokens.text_secondary)
                            .font(&tokens.font_sans),
                    ),
                    Box::new(
                        TextInput::new("nl-sunset-input")
                            .placeholder("18:30")
                            .width(Parent)
                            .size(typography::SECONDARY)
                            .color(tokens.text_primary)
                            .on_change(|val| {
                                SettingsService::write().sunset_draft = val;
                            }),
                    ),
                ])
                .gap(4.0)
                .width(120.0),
            ),
            Box::new(
                Rectangle::new()
                    .width(110.0)
                    .height(32.0)
                    .radius(radius::SM)
                    .fill(tokens.accent)
                    .cursor(Pointer)
                    .align_child(Align::Center, Align::Center)
                    .on_click(move |_| {
                        let svc = SettingsService::read();
                        let sr = svc.sunrise_draft.clone();
                        let ss = svc.sunset_draft.clone();
                        drop(svc);
                        match NightLightService::set_schedule(&sr, &ss) {
                            Ok(()) => {
                                SettingsService::write().status_message = Some((
                                    format!("Night Light schedule applied ({sr}–{ss})"),
                                    false,
                                ));
                            }
                            Err(err) => {
                                SettingsService::write().status_message = Some((err, true));
                            }
                        }
                        amane::request_frame();
                    })
                    .child(
                        Text::new("Apply Schedule")
                            .size(typography::CAPTION)
                            .weight(Weight::SemiBold)
                            .color(tokens.text_on_accent)
                            .font(&tokens.font_sans),
                    ),
            ),
        ])
        .gap(12.0)
        .align(Align::End);

        nl_col_children.push(Box::new(schedule_row));
        nl_card_h += 56.0;
    }

    let night_light_card = Rectangle::new()
        .width(Parent)
        .height(nl_card_h)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(Column::new(nl_col_children).gap(8.0).width(Parent));
    rows.push(Box::new(night_light_card));

    Box::new(Column::new(rows).gap(12.0).width(Parent))
}

// ---------------------------------------------------------------------------
// 4. WORKSPACES TAB
// ---------------------------------------------------------------------------
