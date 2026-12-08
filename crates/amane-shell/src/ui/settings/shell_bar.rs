use super::*;

pub(super) fn render_shell_bar_tab(
    manifest: &crate::config::ShellManifest,
    tokens: &ThemeTokens,
) -> Box<dyn Widget> {
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();

    // 1. Bar Position (bottom vs top)
    let is_bottom = manifest.bar.position == "bottom";
    let pos_card = Rectangle::new()
        .width(Parent)
        .height(106.0)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Column::new(vec![
                Box::new(
                    Text::new("Bar Position")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(
                    Text::new("Dock & status line placement along screen edges")
                        .size(typography::SECONDARY)
                        .color(tokens.text_muted)
                        .font(&tokens.font_sans),
                ),
                Box::new(
                    Row::new(vec![
                        Box::new(
                            Rectangle::new()
                                .width(210.0)
                                .height(32.0)
                                .radius(radius::SM)
                                .fill(if is_bottom {
                                    tokens.accent
                                } else {
                                    tokens.surface_elevated
                                })
                                .border(
                                    1.0,
                                    if is_bottom {
                                        tokens.accent
                                    } else {
                                        tokens.border_specular
                                    },
                                )
                                .cursor(Pointer)
                                .padding(pad_sym(12.0, 0.0))
                                .align_child(Align::Center, Align::Center)
                                .on_click(|_| {
                                    let _ = ConfigService::update_and_save(|m| {
                                        m.bar.position = "bottom".to_string();
                                    });
                                })
                                .child(
                                    Text::new("󰘳 Bottom (Taskbar)")
                                        .size(typography::SECONDARY)
                                        .weight(if is_bottom {
                                            Weight::SemiBold
                                        } else {
                                            Weight::Regular
                                        })
                                        .color(if is_bottom {
                                            tokens.text_on_accent
                                        } else {
                                            tokens.text_secondary
                                        })
                                        .font(&tokens.font_sans),
                                ),
                        ),
                        Box::new(
                            Rectangle::new()
                                .width(210.0)
                                .height(32.0)
                                .radius(radius::SM)
                                .fill(if !is_bottom {
                                    tokens.accent
                                } else {
                                    tokens.surface_elevated
                                })
                                .border(
                                    1.0,
                                    if !is_bottom {
                                        tokens.accent
                                    } else {
                                        tokens.border_specular
                                    },
                                )
                                .cursor(Pointer)
                                .padding(pad_sym(12.0, 0.0))
                                .align_child(Align::Center, Align::Center)
                                .on_click(|_| {
                                    let _ = ConfigService::update_and_save(|m| {
                                        m.bar.position = "top".to_string();
                                    });
                                })
                                .child(
                                    Text::new("󰘲 Top (Panel)")
                                        .size(typography::SECONDARY)
                                        .weight(if !is_bottom {
                                            Weight::SemiBold
                                        } else {
                                            Weight::Regular
                                        })
                                        .color(if !is_bottom {
                                            tokens.text_on_accent
                                        } else {
                                            tokens.text_secondary
                                        })
                                        .font(&tokens.font_sans),
                                ),
                        ),
                    ])
                    .gap(spacing::GAP_SM),
                ),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(pos_card));

    // 2. Bar Height
    let heights = &[40.0, 44.0, 48.0, 54.0];
    let cur_h = manifest.bar.height;
    let mut height_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &h in heights {
        let is_cur = (cur_h - h).abs() < 0.5;
        let btn = Rectangle::new()
            .width(155.5)
            .height(30.0)
            .radius(radius::SM)
            .fill(if is_cur {
                tokens.accent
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
            .padding(pad_sym(10.0, 0.0))
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                let _ = ConfigService::update_and_save(|m| {
                    m.bar.height = h;
                });
            })
            .child(
                Text::new(format!("{h} px"))
                    .size(typography::SECONDARY)
                    .weight(if is_cur {
                        Weight::SemiBold
                    } else {
                        Weight::Regular
                    })
                    .color(if is_cur {
                        tokens.text_on_accent
                    } else {
                        tokens.text_secondary
                    })
                    .font(&tokens.font_sans),
            );
        height_buttons.push(Box::new(btn));
    }

    let height_card = Rectangle::new()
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
                    Text::new("Bar Height")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(Row::new(height_buttons).gap(spacing::GAP_SM)),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(height_card));

    // 3. Timeouts (OSD & Notifications)
    let timeouts_card = Rectangle::new()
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
                    Text::new("Display Timeouts")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(
                    Row::new(vec![
                        Box::new(
                            Text::new(format!("OSD Timeout: {} ms", manifest.osd.timeout_ms))
                                .size(typography::SECONDARY)
                                .color(tokens.text_secondary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new(format!(
                                "• Notifications: {} ms",
                                manifest.notifications.timeout_ms
                            ))
                            .size(typography::SECONDARY)
                            .color(tokens.text_muted)
                            .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(spacing::GAP_SM),
                ),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(timeouts_card));

    // 4. Default Terminal
    let terms = &["ghostty", "foot", "kitty"];
    let cur_term = &manifest.terminal.default;
    let mut term_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &t in terms {
        let is_cur = cur_term == t;
        let btn = Rectangle::new()
            .width(120.0)
            .height(30.0)
            .radius(radius::SM)
            .fill(if is_cur {
                tokens.accent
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
            .padding(pad_sym(12.0, 0.0))
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                let _ = ConfigService::update_and_save(|m| {
                    m.terminal.default = t.to_string();
                });
            })
            .child(
                Text::new(t)
                    .size(typography::SECONDARY)
                    .weight(if is_cur {
                        Weight::SemiBold
                    } else {
                        Weight::Regular
                    })
                    .color(if is_cur {
                        tokens.text_on_accent
                    } else {
                        tokens.text_secondary
                    })
                    .font(&tokens.font_sans),
            );
        term_buttons.push(Box::new(btn));
    }

    let term_card = Rectangle::new()
        .width(Parent)
        .height(96.0)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Column::new(vec![
                Box::new(
                    Text::new("Default Terminal Emulator")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(
                    Text::new("Used for sidecar terminal and CLI shortcut spawning")
                        .size(typography::SECONDARY)
                        .color(tokens.text_muted)
                        .font(&tokens.font_sans),
                ),
                Box::new(Row::new(term_buttons).gap(spacing::GAP_SM)),
            ])
            .gap(8.0),
        );
    rows.push(Box::new(term_card));

    Box::new(Column::new(rows).gap(12.0).width(Parent))
}
