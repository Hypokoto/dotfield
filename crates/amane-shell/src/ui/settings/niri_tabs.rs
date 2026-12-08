use super::*;

pub(super) fn render_workspaces_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
    let state = NiriConfigService::read().state.clone();
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();

    // Status Banner if any
    if let Some(ref st) = state.last_status {
        let is_err = st.contains("Validation failed") || st.contains("failed");
        let banner = Rectangle::new()
            .width(Parent)
            .height(38.0)
            .radius(radius::SM)
            .fill(if is_err {
                Color::rgba(240, 60, 60, 30)
            } else {
                Color::rgba(40, 200, 100, 30)
            })
            .border(
                1.0,
                if is_err {
                    Color::rgba(240, 80, 80, 150)
                } else {
                    Color::rgba(60, 220, 120, 150)
                },
            )
            .padding(pad_sym(12.0, 0.0))
            .align_child(Align::Start, Align::Center)
            .child(
                Text::new(format!("󰋽 {st}"))
                    .size(typography::SECONDARY)
                    .color(if is_err {
                        Color::rgb(255, 180, 180)
                    } else {
                        Color::rgb(180, 255, 200)
                    })
                    .font(&tokens.font_sans),
            );
        rows.push(Box::new(banner));
    }

    // 1. Gaps
    let gaps_opts = &[0.0, 4.0, 8.0, 12.0, 16.0, 24.0];
    let cur_gap = state.gaps;
    let mut gap_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &g in gaps_opts {
        let is_cur = (cur_gap - g).abs() < 0.5;
        let btn = Rectangle::new()
            .width(101.0)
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
                let _ = NiriConfigService::update_and_validate(|s| {
                    s.gaps = g;
                });
            })
            .child(
                Text::new(format!("{g} px"))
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
        gap_buttons.push(Box::new(btn));
    }

    let gap_card = Rectangle::new()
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
                    Text::new("Inner & Outer Workspace Gaps")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(Row::new(gap_buttons).gap(spacing::GAP_SM)),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(gap_card));

    // 2. Default Column Width
    let widths = &[
        (0.33333, "1/3 Screen"),
        (0.5, "1/2 Screen"),
        (0.66667, "2/3 Screen"),
        (1.0, "Full Screen"),
    ];
    let cur_col = state.default_column_width;
    let mut col_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &(w, label) in widths {
        let is_cur = (cur_col - w).abs() < 0.05;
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
                let _ = NiriConfigService::update_and_validate(|s| {
                    s.default_column_width = w;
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
        col_buttons.push(Box::new(btn));
    }

    let col_card = Rectangle::new()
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
                    Text::new("Default Window Column Width")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(Row::new(col_buttons).gap(spacing::GAP_SM)),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(col_card));

    // 3. Center Focused Column
    let centers = &[
        ("never", "Never"),
        ("always", "Always"),
        ("on-overflow", "On Overflow"),
    ];
    let cur_center = &state.center_focused_column;
    let mut center_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &(mode, label) in centers {
        let is_cur = cur_center == mode;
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
                let _ = NiriConfigService::update_and_validate(|s| {
                    s.center_focused_column = mode.to_string();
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
        center_buttons.push(Box::new(btn));
    }

    let center_card = Rectangle::new()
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
                    Text::new("Center Focused Window Column")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(Row::new(center_buttons).gap(spacing::GAP_SM)),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(center_card));

    Box::new(Column::new(rows).gap(12.0).width(Parent))
}

// ---------------------------------------------------------------------------
// 5. ANIMATIONS TAB
// ---------------------------------------------------------------------------

pub(super) fn render_animations_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
    let state = NiriConfigService::read().state.clone();
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();

    // 1. Animations Toggle Card
    let anim_enabled = state.animations_enabled;
    let toggle_card = Rectangle::new()
        .width(Parent)
        .height(72.0)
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
                            Text::new("Window & Workspace Animations")
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new(
                                "Smooth spring physics and transition animations across Niri.",
                            )
                            .size(typography::SECONDARY)
                            .color(tokens.text_muted)
                            .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(4.0)
                    .width(550.0),
                ),
                Box::new(components::pill_switch(anim_enabled, tokens, move || {
                    let _ = NiriConfigService::update_and_validate(|s| {
                        s.animations_enabled = !anim_enabled;
                    });
                })),
            ])
            .justify(amane::SpaceBetween)
            .align(Align::Center)
            .width(Parent),
        );
    rows.push(Box::new(toggle_card));

    // 2. Animation Duration Presets
    let durations = &[
        (100, "100 ms (Snappy)"),
        (200, "200 ms (Standard)"),
        (350, "350 ms (Smooth)"),
        (500, "500 ms (Cinematic)"),
    ];
    let cur_dur = state.animation_duration_ms;
    let mut dur_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &(d, label) in durations {
        let is_cur = cur_dur == d;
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
                let _ = NiriConfigService::update_and_validate(|s| {
                    s.animation_duration_ms = d;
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
        dur_buttons.push(Box::new(btn));
    }

    let dur_card = Rectangle::new()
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
                    Text::new("Animation Transition Duration")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(Row::new(dur_buttons).gap(spacing::GAP_SM)),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(dur_card));

    // 3. Easing Curve Presets
    let curves = &[
        ("ease-out-cubic", "Ease-Out Cubic"),
        ("ease-out-quad", "Ease-Out Quad"),
        ("linear", "Linear"),
    ];
    let cur_curve = &state.animation_curve;
    let mut curve_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &(c, label) in curves {
        let is_cur = cur_curve == c;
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
                let _ = NiriConfigService::update_and_validate(|s| {
                    s.animation_curve = c.to_string();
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
        curve_buttons.push(Box::new(btn));
    }

    let curve_card = Rectangle::new()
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
                    Text::new("Animation Easing Curve")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(Row::new(curve_buttons).gap(spacing::GAP_SM)),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(curve_card));

    Box::new(Column::new(rows).gap(12.0).width(Parent))
}

// ---------------------------------------------------------------------------
// 6. WINDOW RULES TAB
// ---------------------------------------------------------------------------

pub(super) fn render_window_rules_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
    let state = NiriConfigService::read().state.clone();
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();

    // 1. Corner Radius
    let radii = &[0.0, 6.0, 8.0, 12.0, 16.0];
    let cur_r = state.corner_radius;
    let mut rad_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &r in radii {
        let is_cur = (cur_r - r).abs() < 0.5;
        let btn = Rectangle::new()
            .width(122.8)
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
                let _ = NiriConfigService::update_and_validate(|s| {
                    s.corner_radius = r;
                });
            })
            .child(
                Text::new(format!("{r} px"))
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
        rad_buttons.push(Box::new(btn));
    }

    let rad_card = Rectangle::new()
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
                    Text::new("Window Corner Radius")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(Row::new(rad_buttons).gap(spacing::GAP_SM)),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(rad_card));

    // 2. Active Window Border Width
    let borders = &[0.0, 1.0, 2.0, 3.0, 4.0];
    let cur_bw = state.border_width;
    let mut bw_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &b in borders {
        let is_cur = (cur_bw - b).abs() < 0.5;
        let btn = Rectangle::new()
            .width(122.8)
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
                let _ = NiriConfigService::update_and_validate(|s| {
                    s.border_width = b;
                });
            })
            .child(
                Text::new(format!("{b} px"))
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
        bw_buttons.push(Box::new(btn));
    }

    let bw_card = Rectangle::new()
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
                    Text::new("Active Window Border Width")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(Row::new(bw_buttons).gap(spacing::GAP_SM)),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(bw_card));

    // 3. Active Window Opacity
    let opacities = &[
        (0.80, "80%"),
        (0.85, "85%"),
        (0.90, "90%"),
        (1.0, "100% (Solid)"),
    ];
    let cur_op = state.active_window_opacity;
    let mut op_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &(op, label) in opacities {
        let is_cur = (cur_op - op).abs() < 0.03;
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
                let _ = NiriConfigService::update_and_validate(|s| {
                    s.active_window_opacity = op;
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
        op_buttons.push(Box::new(btn));
    }

    let op_card = Rectangle::new()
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
                    Text::new("Window Transparency & Opacity")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(Row::new(op_buttons).gap(spacing::GAP_SM)),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(op_card));

    Box::new(Column::new(rows).gap(12.0).width(Parent))
}

// ---------------------------------------------------------------------------
// 7. KEYBOARD SHORTCUTS TAB
// ---------------------------------------------------------------------------

pub(super) fn render_input_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
    let state = NiriConfigService::read().state.clone();
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();

    // 1. Touchpad Natural Scroll
    let nat_scroll = state.natural_scroll;
    let nat_card = Rectangle::new()
        .width(Parent)
        .height(72.0)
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
                            Text::new("Natural Scrolling")
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new("Reverse scrolling direction on touchpad and wheel.")
                                .size(typography::SECONDARY)
                                .color(tokens.text_muted)
                                .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(4.0)
                    .width(550.0),
                ),
                Box::new(components::pill_switch(nat_scroll, tokens, move || {
                    let _ = NiriConfigService::update_and_validate(|s| {
                        s.natural_scroll = !nat_scroll;
                    });
                })),
            ])
            .justify(amane::SpaceBetween)
            .align(Align::Center)
            .width(Parent),
        );
    rows.push(Box::new(nat_card));

    // 2. Tap-to-Click
    let tap = state.tap_to_click;
    let tap_card = Rectangle::new()
        .width(Parent)
        .height(72.0)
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
                            Text::new("Tap to Click")
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new("Tap touchpad surface for left-click events.")
                                .size(typography::SECONDARY)
                                .color(tokens.text_muted)
                                .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(4.0)
                    .width(550.0),
                ),
                Box::new(components::pill_switch(tap, tokens, move || {
                    let _ = NiriConfigService::update_and_validate(|s| {
                        s.tap_to_click = !tap;
                    });
                })),
            ])
            .justify(amane::SpaceBetween)
            .align(Align::Center)
            .width(Parent),
        );
    rows.push(Box::new(tap_card));

    // 3. Keyboard Repeat Delay & Rate
    let delays = &[(150, "150 ms (Fast)"), (200, "200 ms"), (300, "300 ms")];
    let cur_del = state.repeat_delay;
    let mut del_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &(d, label) in delays {
        let is_cur = cur_del == d;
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
                let _ = NiriConfigService::update_and_validate(|s| {
                    s.repeat_delay = d;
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
        del_buttons.push(Box::new(btn));
    }

    let del_card = Rectangle::new()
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
                    Text::new("Keyboard Repeat Delay")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(Row::new(del_buttons).gap(spacing::GAP_SM)),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(del_card));

    Box::new(Column::new(rows).gap(12.0).width(Parent))
}

// ---------------------------------------------------------------------------
// 9. AUDIO & BLUETOOTH TAB
// ---------------------------------------------------------------------------
