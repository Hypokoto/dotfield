use super::*;

pub(super) fn render_appearance_tab(
    manifest: &crate::config::ShellManifest,
    tokens: &ThemeTokens,
) -> Box<dyn Widget> {
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    let usable_width = DETAIL_WIDTH - 36.0; // 710.0 - 36.0 = 674.0

    let current_style = &manifest.theme.style;
    let is_dark_mode = manifest.theme.dark_mode;
    let selected_family = AppearanceService::read().selected_palette_family.clone();

    // 0. Dark / Light Mode Toggler
    let mode_btn = |label: &'static str, target_dark: bool, active: bool| -> Rectangle {
        Rectangle::new()
            .width(96.0)
            .height(34.0)
            .radius(CLAY_TILE_RADIUS)
            .fill(if active {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(1.0, clay_border_color(tokens, active))
            .cursor(Pointer)
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                AppearanceService::toggle_color_mode(target_dark);
            })
            .child(
                Text::new(label)
                    .size(typography::SECONDARY)
                    .weight(if active {
                        Weight::SemiBold
                    } else {
                        Weight::Regular
                    })
                    .color(if active {
                        tokens.accent
                    } else {
                        tokens.text_secondary
                    })
                    .font(&tokens.font_sans),
            )
    };

    let sync_apps_enabled = ConfigService::read().manifest.theme.sync_apps;
    let sync_pill = Rectangle::new()
        .width(126.0)
        .height(34.0)
        .radius(CLAY_TILE_RADIUS)
        .fill(if sync_apps_enabled {
            tokens.accent_subtle
        } else {
            tokens.surface_elevated
        })
        .border(1.0, clay_border_color(tokens, sync_apps_enabled))
        .cursor(Pointer)
        .align_child(Align::Center, Align::Center)
        .on_click(|_| {
            AppearanceService::toggle_sync_apps();
        })
        .child(
            Text::new(if sync_apps_enabled {
                "󰑓  Sync Apps"
            } else {
                "󰑓  Amane Only"
            })
            .size(typography::CAPTION)
            .weight(Weight::SemiBold)
            .color(if sync_apps_enabled {
                tokens.accent
            } else {
                tokens.text_muted
            })
            .font(&tokens.font_sans),
        );

    let mode_card = Rectangle::new()
        .width(Parent)
        .height(66.0)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_sym(14.0, 12.0))
        .child(
            Row::new(vec![
                Box::new(
                    Column::new(vec![
                        Box::new(
                            Text::new("Color Mode")
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new("Smart-switches theme, GTK, terminals & TUI apps")
                                .size(typography::CAPTION)
                                .color(tokens.text_muted)
                                .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(2.0),
                ),
                Box::new(
                    Row::new(vec![
                        Box::new(sync_pill),
                        Box::new(mode_btn("󰖔  Dark", true, is_dark_mode)),
                        Box::new(mode_btn("󰖙  Light", false, !is_dark_mode)),
                    ])
                    .gap(8.0),
                ),
            ])
            .width(Parent)
            .justify(amane::Justify::SpaceBetween)
            .align(Align::Center),
        );
    rows.push(Box::new(mode_card));

    // 0b. Theme & Color Palettes (PALETTE.md default + Gruvbox, Everforest, Ayu, Catppuccin, Obsidian, Monokai, Tokyo Night, Kanagawa, More)
    let mut family_pills: Vec<Box<dyn Widget>> = Vec::new();
    for &fam in PALETTE_FAMILIES {
        let is_fam = selected_family == fam;
        let pill_w = (fam.len() as f32 * 7.2 + 22.0).max(52.0);
        let fam_owned = fam.to_string();
        let pill = Rectangle::new()
            .width(pill_w)
            .height(26.0)
            .radius(radius::PILL)
            .fill(if is_fam {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(1.0, clay_border_color(tokens, is_fam))
            .cursor(Pointer)
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                AppearanceService::write().selected_palette_family = fam_owned.clone();
                amane::request_frame();
            })
            .child(
                Text::new(fam)
                    .size(typography::CAPTION)
                    .weight(if is_fam {
                        Weight::SemiBold
                    } else {
                        Weight::Regular
                    })
                    .color(if is_fam {
                        tokens.accent
                    } else {
                        tokens.text_secondary
                    })
                    .font(&tokens.font_sans),
            );
        family_pills.push(Box::new(pill));
    }

    let mut fam_row_1: Vec<Box<dyn Widget>> = Vec::new();
    let mut fam_row_2: Vec<Box<dyn Widget>> = Vec::new();
    for (idx, pill) in family_pills.into_iter().enumerate() {
        if idx < 6 {
            fam_row_1.push(pill);
        } else {
            fam_row_2.push(pill);
        }
    }

    let col_w = (usable_width - 28.0 - 12.0) / 2.0; // 317.0 px inside 14px card padding
    let filtered_palettes: Vec<&crate::services::palettes::PaletteSpec> = PALETTES
        .iter()
        .filter(|p| {
            if selected_family == "All" {
                p.is_dark == is_dark_mode
            } else {
                p.family == selected_family
            }
        })
        .collect();

    let mut palette_cards: Vec<Box<dyn Widget>> = Vec::new();
    for spec in &filtered_palettes {
        let is_cur = current_style == spec.id;
        let dot = |hex: &'static str| -> Box<dyn Widget> {
            Box::new(
                Rectangle::new()
                    .width(9.0)
                    .height(9.0)
                    .radius(radius::PILL)
                    .fill(Color::from(hex))
                    .border(1.0, tokens.border_specular),
            )
        };
        let mode_tag = if spec.is_dark { "Dark" } else { "Light" };
        let spec_copy = **spec;

        let card = Rectangle::new()
            .width(col_w)
            .height(50.0)
            .radius(CLAY_TILE_RADIUS)
            .fill(if is_cur {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(1.0, clay_border_color(tokens, is_cur))
            .cursor(Pointer)
            .padding(pad_sym(12.0, 8.0))
            .on_click(move |_| {
                AppearanceService::apply_palette(&spec_copy);
            })
            .child(
                Row::new(vec![
                    Box::new(
                        Column::new(vec![
                            Box::new(
                                Text::new(spec.name)
                                    .size(typography::SECONDARY)
                                    .weight(Weight::SemiBold)
                                    .color(if is_cur {
                                        tokens.accent
                                    } else {
                                        tokens.text_primary
                                    })
                                    .font(&tokens.font_sans),
                            ),
                            Box::new(
                                Row::new(vec![
                                    dot(spec.bg),
                                    dot(spec.surface),
                                    dot(spec.accent),
                                    dot(spec.fg),
                                ])
                                .gap(4.0)
                                .align(Align::Center),
                            ),
                        ])
                        .gap(4.0),
                    ),
                    Box::new(
                        Rectangle::new()
                            .width(42.0)
                            .height(18.0)
                            .radius(radius::PILL)
                            .fill(tokens.bg)
                            .border(1.0, tokens.border_specular)
                            .align_child(Align::Center, Align::Center)
                            .child(
                                Text::new(mode_tag)
                                    .size(9.5)
                                    .color(tokens.text_muted)
                                    .font(&tokens.font_mono),
                            ),
                    ),
                ])
                .width(Parent)
                .justify(amane::Justify::SpaceBetween)
                .align(Align::Center),
            );
        palette_cards.push(Box::new(card));
    }

    let mut palette_grid_rows: Vec<Box<dyn Widget>> = Vec::new();
    let mut pit = palette_cards.into_iter();
    while let Some(left) = pit.next() {
        if let Some(right) = pit.next() {
            palette_grid_rows.push(Box::new(Row::new(vec![left, right]).gap(12.0)));
        } else {
            palette_grid_rows.push(Box::new(Row::new(vec![left]).gap(12.0)));
        }
    }

    let palette_row_count = palette_grid_rows.len();
    let palettes_card_h = 114.0
        + (palette_row_count as f32 * 50.0)
        + (palette_row_count.saturating_sub(1) as f32 * 10.0);

    let palettes_card = Rectangle::new()
        .width(Parent)
        .height(palettes_card_h)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Column::new(vec![
                Box::new(
                    Row::new(vec![
                        Box::new(
                            Text::new("Color Palettes")
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new(
                                "• PALETTE.md default + Gruvbox, Everforest, Catppuccin & more",
                            )
                            .size(typography::CAPTION)
                            .color(tokens.text_muted)
                            .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(8.0)
                    .align(Align::Center),
                ),
                Box::new(
                    Column::new(vec![
                        Box::new(Row::new(fam_row_1).gap(6.0)),
                        Box::new(Row::new(fam_row_2).gap(6.0)),
                    ])
                    .gap(6.0),
                ),
                Box::new(Column::new(palette_grid_rows).gap(10.0)),
            ])
            .gap(10.0),
        );
    rows.push(Box::new(palettes_card));

    // 1. One-Click Rice Profiles (2 columns x 3 rows = 6 profiles)
    let mut profile_cards: Vec<Box<dyn Widget>> = Vec::new();

    for p in PROFILES {
        let is_cur = current_style == p.shell_style;
        let p_accent_color = Color::from(p.accent);

        let card = Rectangle::new()
            .width(col_w)
            .height(68.0)
            .radius(radius::MD)
            .fill(if is_cur {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(1.0, clay_border_color(tokens, is_cur))
            .cursor(Pointer)
            .padding(pad_all(12.0))
            .on_click({
                let p = p.clone();
                move |_| {
                    AppearanceService::apply_rice_profile(&p);
                }
            })
            .child(
                Column::new(vec![
                    Box::new(
                        Row::new(vec![
                            Box::new(
                                Rectangle::new()
                                    .width(10.0)
                                    .height(10.0)
                                    .radius(radius::PILL)
                                    .fill(p_accent_color),
                            ),
                            Box::new(
                                Text::new(p.name)
                                    .size(typography::BODY)
                                    .weight(Weight::SemiBold)
                                    .color(if is_cur {
                                        tokens.accent
                                    } else {
                                        tokens.text_primary
                                    })
                                    .font(&tokens.font_sans),
                            ),
                            Box::new(
                                Rectangle::new()
                                    .width(90.0)
                                    .height(18.0)
                                    .radius(radius::PILL)
                                    .fill(tokens.bg)
                                    .border(1.0, tokens.border_specular)
                                    .padding(pad_sym(7.0, 1.0))
                                    .child(
                                        Text::new(p.shell_style)
                                            .size(10.0)
                                            .color(tokens.text_muted)
                                            .font(&tokens.font_mono),
                                    ),
                            ),
                        ])
                        .gap(8.0)
                        .align(Align::Center),
                    ),
                    Box::new(
                        Text::new(p.description)
                            .size(typography::CAPTION)
                            .color(tokens.text_muted)
                            .font(&tokens.font_sans),
                    ),
                ])
                .gap(6.0),
            );
        profile_cards.push(Box::new(card));
    }

    // Pair up into 3 rows of 2 (preserving forward order)
    let mut profile_grid_rows: Vec<Box<dyn Widget>> = Vec::new();
    let mut it = profile_cards.into_iter();
    while let Some(left) = it.next() {
        if let Some(right) = it.next() {
            profile_grid_rows.push(Box::new(Row::new(vec![left, right]).gap(12.0)));
        } else {
            profile_grid_rows.push(Box::new(Row::new(vec![left]).gap(12.0)));
        }
    }

    let profile_rows_count = profile_grid_rows.len();
    let profiles_card_h = 58.0
        + (profile_rows_count as f32 * 68.0)
        + (profile_rows_count.saturating_sub(1) as f32 * 10.0);

    let profiles_card = Rectangle::new()
        .width(Parent)
        .height(profiles_card_h)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Column::new(vec![
                Box::new(
                    Row::new(vec![
                        Box::new(
                            Text::new("One-Click Rice Profiles")
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new("• Complete shell & desktop presets")
                                .size(typography::SECONDARY)
                                .color(tokens.text_muted)
                                .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(8.0)
                    .align(Align::Center),
                ),
                Box::new(Column::new(profile_grid_rows).gap(10.0)),
            ])
            .gap(12.0),
        );
    rows.push(Box::new(profiles_card));

    // 1b. Save / Load Custom Rice Profiles
    let custom_profiles = AppearanceService::read().custom_profiles.clone();
    let mut custom_rows: Vec<Box<dyn Widget>> = Vec::new();
    for cp in &custom_profiles {
        let cp_apply = cp.clone();
        let cp_del_id = cp.id.clone();
        let cp_accent = {
            let h = cp.accent.trim_start_matches('#');
            if h.len() == 6 {
                let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(120);
                let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(120);
                let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(200);
                Color::rgb(r, g, b)
            } else {
                tokens.accent
            }
        };
        let row = Rectangle::new()
            .width(Parent)
            .height(42.0)
            .radius(CLAY_TILE_RADIUS)
            .fill(tokens.surface_elevated)
            .border(1.0, tokens.border_specular)
            .padding(pad_sym(10.0, 0.0))
            .align_child(Align::Start, Align::Center)
            .child(
                Row::new(vec![
                    Box::new(
                        Row::new(vec![
                            Box::new(
                                Rectangle::new()
                                    .width(12.0)
                                    .height(12.0)
                                    .radius(radius::PILL)
                                    .fill(cp_accent),
                            ),
                            Box::new(
                                Text::new(truncate_ellipsis(&cp.name, 26))
                                    .size(typography::SECONDARY)
                                    .weight(Weight::SemiBold)
                                    .color(tokens.text_primary)
                                    .font(&tokens.font_sans),
                            ),
                            Box::new(
                                Text::new(format!("{} • {}", cp.style, cp.accent))
                                    .size(typography::CAPTION)
                                    .color(tokens.text_muted)
                                    .font(&tokens.font_mono),
                            ),
                        ])
                        .gap(8.0)
                        .align(Align::Center),
                    ),
                    Box::new(
                        Row::new(vec![
                            Box::new(
                                Rectangle::new()
                                    .width(68.0)
                                    .height(28.0)
                                    .radius(radius::SM)
                                    .fill(tokens.surface_active)
                                    .border(1.0, tokens.border_focus)
                                    .padding(pad_sym(8.0, 0.0))
                                    .align_child(Align::Center, Align::Center)
                                    .cursor(Pointer)
                                    .on_click(move |_| {
                                        AppearanceService::apply_custom_profile(&cp_apply);
                                    })
                                    .child(
                                        Text::new("Apply")
                                            .size(typography::CAPTION)
                                            .weight(Weight::SemiBold)
                                            .color(tokens.text_primary)
                                            .font(&tokens.font_sans),
                                    ),
                            ),
                            Box::new(
                                Rectangle::new()
                                    .width(64.0)
                                    .height(28.0)
                                    .radius(radius::SM)
                                    .fill(tokens.surface)
                                    .border(1.0, tokens.border_specular)
                                    .padding(pad_sym(8.0, 0.0))
                                    .align_child(Align::Center, Align::Center)
                                    .cursor(Pointer)
                                    .on_click(move |_| {
                                        AppearanceService::delete_custom_profile(&cp_del_id);
                                    })
                                    .child(
                                        Text::new("Delete")
                                            .size(typography::CAPTION)
                                            .color(tokens.text_secondary)
                                            .font(&tokens.font_sans),
                                    ),
                            ),
                        ])
                        .gap(6.0)
                        .align(Align::Center),
                    ),
                ])
                .justify(amane::SpaceBetween)
                .align(Align::Center)
                .width(Parent),
            );
        custom_rows.push(Box::new(row));
    }

    let custom_count = custom_rows.len();
    let custom_card_h = 104.0
        + if custom_count > 0 {
            10.0 + (custom_count as f32 * 42.0) + (custom_count.saturating_sub(1) as f32 * 8.0)
        } else {
            0.0
        };

    let mut custom_children: Vec<Box<dyn Widget>> = vec![
        Box::new(
            Row::new(vec![
                Box::new(
                    Text::new("Custom Rice Profiles")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(
                    Text::new("• Save & reload your current look")
                        .size(typography::SECONDARY)
                        .color(tokens.text_muted)
                        .font(&tokens.font_sans),
                ),
            ])
            .gap(8.0)
            .align(Align::Center),
        ),
        Box::new(
            Row::new(vec![
                Box::new(
                    Rectangle::new()
                        .width(494.0)
                        .height(32.0)
                        .radius(radius::SM)
                        .fill(tokens.surface_elevated)
                        .border(1.0, tokens.border_specular)
                        .padding(pad_sym(10.0, 0.0))
                        .align_child(Align::Start, Align::Center)
                        .child(
                            TextInput::new("custom-profile-name-input")
                                .width(Parent)
                                .placeholder("New profile name (e.g. Late Night)")
                                .size(typography::SECONDARY)
                                .color(tokens.text_primary)
                                .on_change(|v| {
                                    SettingsService::write().profile_name_draft = v;
                                })
                                .on_submit(|v| {
                                    AppearanceService::save_current_as_profile(&v);
                                    TextInput::set_text("custom-profile-name-input", "");
                                    SettingsService::write().profile_name_draft.clear();
                                    amane::clear_focus();
                                }),
                        ),
                ),
                Box::new(
                    Rectangle::new()
                        .width(142.0)
                        .height(32.0)
                        .radius(radius::SM)
                        .fill(tokens.accent)
                        .padding(pad_sym(12.0, 0.0))
                        .align_child(Align::Center, Align::Center)
                        .cursor(Pointer)
                        .on_click(|_| {
                            let name = SettingsService::read().profile_name_draft.clone();
                            AppearanceService::save_current_as_profile(&name);
                            TextInput::set_text("custom-profile-name-input", "");
                            SettingsService::write().profile_name_draft.clear();
                            amane::clear_focus();
                        })
                        .child(
                            Text::new("Save Profile")
                                .size(typography::SECONDARY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_on_accent)
                                .font(&tokens.font_sans),
                        ),
                ),
            ])
            .gap(10.0)
            .align(Align::Center)
            .width(Parent),
        ),
    ];
    if !custom_rows.is_empty() {
        custom_children.push(Box::new(Column::new(custom_rows).gap(8.0).width(Parent)));
    }

    let custom_profiles_card = Rectangle::new()
        .width(Parent)
        .height(custom_card_h)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(Column::new(custom_children).gap(10.0).width(Parent));
    rows.push(Box::new(custom_profiles_card));

    // 2. Accent Color Customization
    let accents = &[
        ("#FF007F", "Magenta"),
        ("#04C5F0", "Cyan"),
        ("#00F5D4", "Mint"),
        ("#FF7F41", "Amber"),
        ("#88C0D0", "Frost"),
        ("#A78BFA", "Violet"),
    ];
    let cur_accent = &manifest.palette.accent;
    let swatch_w = (usable_width - 28.0 - 5.0 * 8.0) / 6.0; // ~98px each
    let mut swatch_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &(hex, label) in accents {
        let is_cur = cur_accent.eq_ignore_ascii_case(hex);
        let color = Color::from(hex);
        let swatch = Rectangle::new()
            .width(swatch_w)
            .height(34.0)
            .radius(CLAY_TILE_RADIUS)
            .fill(if is_cur {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(1.0, clay_border_color(tokens, is_cur))
            .cursor(Pointer)
            .padding(pad_sym(8.0, 0.0))
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                AppearanceService::apply_accent(hex);
            })
            .child(
                Row::new(vec![
                    Box::new(
                        Rectangle::new()
                            .width(12.0)
                            .height(12.0)
                            .radius(radius::PILL)
                            .fill(color),
                    ),
                    Box::new(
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
                                tokens.text_primary
                            })
                            .font(&tokens.font_sans),
                    ),
                ])
                .gap(6.0)
                .align(Align::Center),
            );
        swatch_buttons.push(Box::new(swatch));
    }

    let (accent_grid, accent_grid_h) = adaptive_grid(swatch_buttons, 6, 34.0, 8.0);
    let accent_card = Rectangle::new()
        .width(Parent)
        .height(56.0 + accent_grid_h)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Column::new(vec![
                Box::new(
                    Row::new(vec![
                        Box::new(
                            Text::new("Accent Color Override")
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new("• Highlights, active pills, indicators, and focus rings")
                                .size(typography::SECONDARY)
                                .color(tokens.text_muted)
                                .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(8.0)
                    .align(Align::Center),
                ),
                accent_grid,
            ])
            .gap(10.0),
        );
    rows.push(Box::new(accent_card));

    // 2b. Custom Colorscheme Builder
    let (c_bg, c_surface, c_accent, c_text, c_err) = {
        let s = SettingsService::read();
        (
            s.custom_bg.clone(),
            s.custom_surface.clone(),
            s.custom_accent.clone(),
            s.custom_text.clone(),
            s.custom_scheme_error.clone(),
        )
    };
    let field_w = (usable_width - 28.0 - 10.0) / 2.0; // 318px each
    type CustomColorField = (&'static str, &'static str, &'static str, Color, fn(String));
    let custom_fields: &[CustomColorField] = &[
        (
            "custom-bg-input",
            "Background",
            "#080B0B",
            if is_valid_hex_color(&c_bg) {
                Color::from(c_bg.as_str())
            } else {
                tokens.bg
            },
            |t| SettingsService::write().custom_bg = t,
        ),
        (
            "custom-surface-input",
            "Surface",
            "#0E1413",
            if is_valid_hex_color(&c_surface) {
                Color::from(c_surface.as_str())
            } else {
                tokens.surface
            },
            |t| SettingsService::write().custom_surface = t,
        ),
        (
            "custom-accent-input",
            "Accent",
            "#2DD4BF",
            if is_valid_hex_color(&c_accent) {
                Color::from(c_accent.as_str())
            } else {
                tokens.accent
            },
            |t| SettingsService::write().custom_accent = t,
        ),
        (
            "custom-text-input",
            "Text Primary",
            "#ECFDF5",
            if is_valid_hex_color(&c_text) {
                Color::from(c_text.as_str())
            } else {
                tokens.text_primary
            },
            |t| SettingsService::write().custom_text = t,
        ),
    ];

    let mut field_widgets: Vec<Box<dyn Widget>> = Vec::new();
    for &(input_id, label, val, preview_col, on_edit) in custom_fields {
        let box_w = Rectangle::new()
            .width(field_w)
            .height(34.0)
            .radius(radius::SM)
            .fill(tokens.surface_elevated)
            .border(1.0, tokens.border_specular)
            .padding(pad_sym(10.0, 0.0))
            .align_child(Align::Start, Align::Center)
            .child(
                Row::new(vec![
                    Box::new(
                        Rectangle::new()
                            .width(14.0)
                            .height(14.0)
                            .radius(radius::XS)
                            .fill(preview_col)
                            .border(1.0, tokens.border_specular),
                    ),
                    Box::new(
                        Text::new(label)
                            .size(typography::CAPTION)
                            .color(tokens.text_muted)
                            .font(&tokens.font_sans),
                    ),
                    Box::new(
                        TextInput::new(input_id)
                            .size(typography::SECONDARY)
                            .color(tokens.text_primary)
                            .placeholder(val)
                            .on_change(move |text| {
                                on_edit(text);
                                amane::request_frame();
                            }),
                    ),
                ])
                .gap(8.0)
                .align(Align::Center)
                .width(Parent),
            );
        field_widgets.push(Box::new(box_w));
    }
    let (custom_grid, custom_grid_h) = adaptive_grid(field_widgets, 2, 34.0, 10.0);

    let mut custom_col_items: Vec<Box<dyn Widget>> = vec![
        Box::new(
            Row::new(vec![
                Box::new(
                    Column::new(vec![
                        Box::new(
                            Text::new("Custom Colorscheme")
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new("Enter #RRGGBB hex values and apply live to shell.toml")
                                .size(typography::SECONDARY)
                                .color(tokens.text_muted)
                                .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(2.0),
                ),
                Box::new(
                    Row::new(vec![
                        Box::new(
                            Rectangle::new()
                                .width(86.0)
                                .height(30.0)
                                .radius(radius::SM)
                                .fill(tokens.surface_elevated)
                                .border(1.0, tokens.border_specular)
                                .padding(pad_sym(8.0, 0.0))
                                .align_child(Align::Center, Align::Center)
                                .cursor(Pointer)
                                .on_click(|_| {
                                    let pal = ConfigService::read().manifest.palette.clone();
                                    {
                                        let mut s = SettingsService::write();
                                        s.custom_bg = pal.background.clone();
                                        s.custom_surface = pal.surface.clone();
                                        s.custom_accent = pal.accent.clone();
                                        s.custom_text = pal.foreground.clone();
                                        s.custom_scheme_error = None;
                                    }
                                    TextInput::set_text("custom-bg-input", &pal.background);
                                    TextInput::set_text("custom-surface-input", &pal.surface);
                                    TextInput::set_text("custom-accent-input", &pal.accent);
                                    TextInput::set_text("custom-text-input", &pal.foreground);
                                    amane::request_frame();
                                })
                                .child(
                                    Text::new("Sync Active")
                                        .size(typography::BADGE)
                                        .weight(Weight::Medium)
                                        .color(tokens.text_primary)
                                        .font(&tokens.font_sans),
                                ),
                        ),
                        Box::new(
                            Rectangle::new()
                                .width(98.0)
                                .height(30.0)
                                .radius(radius::SM)
                                .fill(tokens.accent)
                                .padding(pad_sym(10.0, 0.0))
                                .align_child(Align::Center, Align::Center)
                                .cursor(Pointer)
                                .on_click(|_| {
                                    let (bg, surf, acc, txt) = {
                                        let s = SettingsService::read();
                                        (
                                            s.custom_bg.trim().to_string(),
                                            s.custom_surface.trim().to_string(),
                                            s.custom_accent.trim().to_string(),
                                            s.custom_text.trim().to_string(),
                                        )
                                    };
                                    if !is_valid_hex_color(&bg)
                                        || !is_valid_hex_color(&surf)
                                        || !is_valid_hex_color(&acc)
                                        || !is_valid_hex_color(&txt)
                                    {
                                        SettingsService::write().custom_scheme_error = Some(
                                            "Invalid hex color (expected #RRGGBB).".to_string(),
                                        );
                                        amane::request_frame();
                                        return;
                                    }
                                    SettingsService::write().custom_scheme_error = None;
                                    let _ = ConfigService::update_and_save(|m| {
                                        m.palette.background = bg.clone();
                                        m.palette.surface = surf.clone();
                                        m.palette.accent = acc.clone();
                                        m.palette.foreground = txt.clone();
                                    });
                                    amane::clear_focus();
                                })
                                .child(
                                    Text::new("Apply Custom")
                                        .size(typography::BADGE)
                                        .weight(Weight::SemiBold)
                                        .color(tokens.text_on_accent)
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
        ),
        custom_grid,
    ];
    let mut custom_card_h = 74.0 + custom_grid_h;
    if let Some(err) = c_err {
        custom_card_h += 22.0;
        custom_col_items.push(Box::new(
            Text::new(err)
                .size(typography::CAPTION)
                .color(tokens.danger)
                .font(&tokens.font_sans),
        ));
    }

    let custom_scheme_card = Rectangle::new()
        .width(Parent)
        .height(custom_card_h)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(Column::new(custom_col_items).gap(10.0).width(Parent));
    rows.push(Box::new(custom_scheme_card));

    // 3. Wallpaper Browser (awww)
    let app_svc = AppearanceService::read();
    let current_wp = app_svc.current_wallpaper.clone();
    let wallpapers = app_svc.wallpapers.clone();
    let gtk_themes = app_svc.gtk_themes.clone();
    let cur_gtk = app_svc.current_gtk_theme.clone();
    let icon_themes = app_svc.icon_themes.clone();
    let cur_icon = app_svc.current_icon_theme.clone();
    let cursor_themes = app_svc.cursor_themes.clone();
    let cur_cursor = app_svc.current_cursor_theme.clone();
    let cur_cursor_size = app_svc.cursor_size;
    let font_families = app_svc.font_families.clone();
    let cur_font = app_svc.current_font.clone();
    drop(app_svc);

    let wp_card_w = (usable_width - 28.0 - 16.0) / 3.0; // 3 columns spaced by 8px
    let wp_count = wallpapers.len();
    let mut wp_items: Vec<Box<dyn Widget>> = Vec::with_capacity(wp_count);
    for wp in &wallpapers {
        let is_cur = current_wp.as_ref() == Some(wp);
        let raw_name = wp
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("wallpaper");
        let wp_name = format_wallpaper_label(raw_name);
        let wp_path = wp.clone();

        let btn = Rectangle::new()
            .width(wp_card_w)
            .height(38.0)
            .radius(CLAY_TILE_RADIUS)
            .fill(if is_cur {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(1.0, clay_border_color(tokens, is_cur))
            .cursor(Pointer)
            .padding(pad_sym(10.0, 0.0))
            .align_child(Align::Start, Align::Center)
            .on_click(move |_| {
                AppearanceService::apply_wallpaper(&wp_path);
            })
            .child(
                Row::new(vec![
                    Box::new(
                        Text::new("󰸉")
                            .size(15.0)
                            .color(if is_cur {
                                tokens.accent
                            } else {
                                tokens.text_muted
                            })
                            .font(&tokens.font_mono)
                            .tight(),
                    ),
                    Box::new(
                        Text::new(wp_name)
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
                    ),
                ])
                .gap(8.0)
                .align(Align::Center),
            );
        wp_items.push(Box::new(btn));
    }

    if !wp_items.is_empty() {
        let mut wp_rows: Vec<Box<dyn Widget>> = Vec::new();
        let mut wp_iter = wp_items.into_iter();
        loop {
            let chunk: Vec<Box<dyn Widget>> = wp_iter.by_ref().take(3).collect();
            if chunk.is_empty() {
                break;
            }
            wp_rows.push(Box::new(Row::new(chunk).gap(8.0)));
        }

        let wp_card_h = wallpaper_card_height(wp_count);
        let wp_card = Rectangle::new()
            .width(Parent)
            .height(wp_card_h)
            .radius(radius::IOS_WIDGET_SM)
            .fill(tokens.surface)
            .border(1.0, tokens.border_specular)
            .shadow(clay_card_shadow())
            .padding(pad_all(14.0))
            .child(
                Column::new(vec![
                    Box::new(
                        Row::new(vec![
                            Box::new(
                                Text::new("Wallpaper Browser (awww)")
                                    .size(typography::BODY)
                                    .weight(Weight::SemiBold)
                                    .color(tokens.text_primary)
                                    .font(&tokens.font_sans),
                            ),
                            Box::new(
                                Text::new(format!("• ~/Pictures/Wallpapers ({wp_count})"))
                                    .size(typography::SECONDARY)
                                    .color(tokens.text_muted)
                                    .font(&tokens.font_sans),
                            ),
                        ])
                        .gap(8.0)
                        .align(Align::Center),
                    ),
                    Box::new(Column::new(wp_rows).gap(8.0)),
                ])
                .gap(10.0),
            );
        rows.push(Box::new(wp_card));
    }

    // 4. GTK & Icon Theme Selectors
    let theme_btn_w = (usable_width - 28.0 - 24.0) / 4.0; // 4 columns spaced by 8px = 155.5px
    let mut gtk_buttons: Vec<Box<dyn Widget>> = Vec::new();
    for g in &gtk_themes {
        let is_cur = cur_gtk == *g;
        let g_clone = g.clone();
        let btn = Rectangle::new()
            .width(theme_btn_w)
            .height(32.0)
            .radius(CLAY_TILE_RADIUS)
            .fill(if is_cur {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(1.0, clay_border_color(tokens, is_cur))
            .cursor(Pointer)
            .padding(pad_sym(8.0, 0.0))
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                AppearanceService::apply_gtk_theme(&g_clone);
            })
            .child(
                Text::new(truncate_ellipsis(g, 19))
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
        gtk_buttons.push(Box::new(btn));
    }

    let mut icon_buttons: Vec<Box<dyn Widget>> = Vec::new();
    for ic in &icon_themes {
        let is_cur = cur_icon == *ic;
        let ic_clone = ic.clone();
        let btn = Rectangle::new()
            .width(theme_btn_w)
            .height(32.0)
            .radius(CLAY_TILE_RADIUS)
            .fill(if is_cur {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(1.0, clay_border_color(tokens, is_cur))
            .cursor(Pointer)
            .padding(pad_sym(8.0, 0.0))
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                AppearanceService::apply_icon_theme(&ic_clone);
            })
            .child(
                Text::new(truncate_ellipsis(ic, 19))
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
        icon_buttons.push(Box::new(btn));
    }

    let (gtk_grid, gtk_grid_h) = adaptive_grid(gtk_buttons, 4, 32.0, spacing::GAP_SM);
    let (icon_grid, icon_grid_h) = adaptive_grid(icon_buttons, 4, 32.0, spacing::GAP_SM);
    let gtk_card = Rectangle::new()
        .width(Parent)
        .height(98.0 + gtk_grid_h + icon_grid_h)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Column::new(vec![
                Box::new(
                    Text::new("GTK & Icon Themes")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(
                    Column::new(vec![
                        Box::new(
                            Text::new("GTK Theme")
                                .size(typography::CAPTION)
                                .color(tokens.text_muted)
                                .font(&tokens.font_sans),
                        ),
                        gtk_grid,
                    ])
                    .gap(4.0),
                ),
                Box::new(
                    Column::new(vec![
                        Box::new(
                            Text::new("Icon Theme")
                                .size(typography::CAPTION)
                                .color(tokens.text_muted)
                                .font(&tokens.font_sans),
                        ),
                        icon_grid,
                    ])
                    .gap(4.0),
                ),
            ])
            .gap(10.0),
        );
    rows.push(Box::new(gtk_card));

    // 5. Cursor Theme & Size Controls
    let cursor_btn_w = (usable_width - 28.0 - 16.0 - 186.0 - 12.0) / 3.0; // Flush with 3x58px + 2x6px size buttons
    let mut cursor_buttons: Vec<Box<dyn Widget>> = Vec::new();
    for cur in cursor_themes.iter().take(3) {
        let is_cur = cur_cursor == *cur;
        let c_clone = cur.clone();
        let btn = Rectangle::new()
            .width(cursor_btn_w)
            .height(32.0)
            .radius(CLAY_TILE_RADIUS)
            .fill(if is_cur {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(1.0, clay_border_color(tokens, is_cur))
            .cursor(Pointer)
            .padding(pad_sym(8.0, 0.0))
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                AppearanceService::apply_cursor_theme(&c_clone);
            })
            .child(
                Text::new(truncate_ellipsis(cur, 18))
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
        cursor_buttons.push(Box::new(btn));
    }

    let sizes = &[24u32, 32, 48];
    let mut size_btns: Vec<Box<dyn Widget>> = Vec::new();
    for &sz in sizes {
        let is_cur = cur_cursor_size == sz;
        let btn = Rectangle::new()
            .width(58.0)
            .height(32.0)
            .radius(CLAY_TILE_RADIUS)
            .fill(if is_cur {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(1.0, clay_border_color(tokens, is_cur))
            .cursor(Pointer)
            .padding(pad_sym(6.0, 0.0))
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                AppearanceService::apply_cursor_size(sz);
            })
            .child(
                Text::new(format!("{sz}px"))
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
        size_btns.push(Box::new(btn));
    }

    let cursor_card = Rectangle::new()
        .width(Parent)
        .height(110.0)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Column::new(vec![
                Box::new(
                    Text::new("Cursor Theme & Size")
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.text_primary)
                        .font(&tokens.font_sans),
                ),
                Box::new(
                    Row::new(vec![
                        Box::new(
                            Column::new(vec![
                                Box::new(
                                    Text::new("Active Theme")
                                        .size(typography::CAPTION)
                                        .color(tokens.text_muted)
                                        .font(&tokens.font_sans),
                                ),
                                Box::new(Row::new(cursor_buttons).gap(6.0)),
                            ])
                            .gap(4.0),
                        ),
                        Box::new(
                            Column::new(vec![
                                Box::new(
                                    Text::new("Pointer Size")
                                        .size(typography::CAPTION)
                                        .color(tokens.text_muted)
                                        .font(&tokens.font_sans),
                                ),
                                Box::new(Row::new(size_btns).gap(6.0)),
                            ])
                            .gap(4.0),
                        ),
                    ])
                    .justify(amane::SpaceBetween)
                    .width(Parent),
                ),
            ])
            .gap(8.0)
            .width(Parent),
        );
    rows.push(Box::new(cursor_card));

    // 6. Font Size & Family Controls
    let font_sizes = &[10.0, 11.5, 13.0, 14.5];
    let cur_size = manifest.theme.font_size;
    let font_btn_w = (usable_width - 28.0 - 24.0) / 4.0;
    let mut size_buttons: Vec<Box<dyn Widget>> = Vec::new();

    for &sz in font_sizes {
        let is_cur = (cur_size - sz).abs() < 0.1;
        let btn = Rectangle::new()
            .width(font_btn_w)
            .height(30.0)
            .radius(CLAY_TILE_RADIUS)
            .fill(if is_cur {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(1.0, clay_border_color(tokens, is_cur))
            .cursor(Pointer)
            .padding(pad_sym(8.0, 0.0))
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                let _ = ConfigService::update_and_save(|m| {
                    m.theme.font_size = sz;
                });
            })
            .child(
                Text::new(format!("{sz} px"))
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
        size_buttons.push(Box::new(btn));
    }

    let mut font_pills: Vec<Box<dyn Widget>> = Vec::new();
    for f in font_families.iter().take(4) {
        let is_cur = cur_font.starts_with(f) || manifest.theme.font_family.starts_with(f);
        let f_clone = f.clone();
        let btn = Rectangle::new()
            .width(font_btn_w)
            .height(30.0)
            .radius(CLAY_TILE_RADIUS)
            .fill(if is_cur {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(1.0, clay_border_color(tokens, is_cur))
            .cursor(Pointer)
            .padding(pad_sym(8.0, 0.0))
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                AppearanceService::apply_font(&f_clone);
            })
            .child(
                Text::new(truncate_ellipsis(f, 19))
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
        font_pills.push(Box::new(btn));
    }

    let font_card = Rectangle::new()
        .width(Parent)
        .height(140.0)
        .radius(radius::IOS_WIDGET_SM)
        .fill(tokens.surface)
        .border(1.0, tokens.border_specular)
        .shadow(clay_card_shadow())
        .padding(pad_all(14.0))
        .child(
            Column::new(vec![
                Box::new(
                    Row::new(vec![
                        Box::new(
                            Text::new("UI Base Font & Scale")
                                .size(typography::BODY)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                        Box::new(
                            Text::new(format!("• Active: {}", manifest.theme.font_family))
                                .size(typography::SECONDARY)
                                .color(tokens.text_muted)
                                .font(&tokens.font_mono),
                        ),
                    ])
                    .gap(8.0)
                    .align(Align::Center),
                ),
                Box::new(Row::new(size_buttons).gap(spacing::GAP_SM)),
                Box::new(Row::new(font_pills).gap(spacing::GAP_SM)),
            ])
            .gap(10.0),
        );
    rows.push(Box::new(font_card));

    Box::new(Column::new(rows).gap(12.0).width(Parent))
}
