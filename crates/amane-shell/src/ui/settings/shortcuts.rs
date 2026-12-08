use super::*;

pub(super) fn truncate_ellipsis(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let keep = max_chars.saturating_sub(3);
    let prefix: String = text.chars().take(keep).collect();
    format!("{prefix}...")
}

fn shortcut_category_icon(category: &str) -> &'static str {
    match category {
        "Shell & Apps" => "󰀻",
        "Windows & Tiling" => "󰖲",
        "Workspaces" => "󰨇",
        "System & Media" => "󰒓",
        _ => "󰌌",
    }
}

pub(super) fn render_shortcuts_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
    let binds = NiriConfigService::read().state.shortcuts.clone();
    let (editing_id, draft, active_filter, status_message) = {
        let svc = SettingsService::read();
        let (editing_id, draft) = match &svc.shortcut_edit {
            ShortcutEditState::Editing { id, draft } => (Some(id.clone()), draft.clone()),
            ShortcutEditState::Idle => (None, String::new()),
        };
        (
            editing_id,
            draft,
            svc.shortcut_filter.clone(),
            svc.status_message.clone(),
        )
    };

    let mut rows: Vec<Box<dyn Widget>> = Vec::new();

    if let Some((msg, is_err)) = status_message {
        let banner = Rectangle::new()
            .width(Parent)
            .height(34.0)
            .radius(radius::SM)
            .fill(if is_err {
                tokens.danger_subtle
            } else {
                tokens.accent_subtle
            })
            .border(
                1.0,
                if is_err {
                    tokens.border_danger
                } else {
                    tokens.border_focus
                },
            )
            .padding(pad_sym(12.0, 6.0))
            .align_child(Align::Start, Align::Center)
            .child(
                Text::new(truncate_ellipsis(&msg, 74))
                    .size(typography::SECONDARY)
                    .weight(Weight::Medium)
                    .color(if is_err {
                        tokens.danger
                    } else {
                        tokens.text_primary
                    })
                    .font(&tokens.font_sans),
            );
        rows.push(Box::new(banner));
    }

    // Category filter bar
    const FILTERS: &[(&str, f32)] = &[
        ("All", 54.0),
        ("Shell & Apps", 112.0),
        ("Windows & Tiling", 142.0),
        ("Workspaces", 104.0),
        ("System & Media", 132.0),
    ];
    let mut filter_pills: Vec<Box<dyn Widget>> = Vec::new();
    for &(cat, pill_w) in FILTERS {
        let is_selected = active_filter == cat;
        let pill = Rectangle::new()
            .width(pill_w)
            .height(28.0)
            .radius(radius::PILL)
            .fill(if is_selected {
                tokens.surface_active
            } else {
                tokens.surface_elevated
            })
            .border(1.0, clay_border_color(tokens, is_selected))
            .padding(pad_sym(10.0, 0.0))
            .cursor(Pointer)
            .align_child(Align::Center, Align::Center)
            .on_click(move |_| {
                {
                    let mut svc = SettingsService::write();
                    svc.shortcut_filter = cat.to_string();
                    svc.shortcut_edit = ShortcutEditState::Idle;
                }
                amane::clear_focus();
                amane::request_frame();
            })
            .child(
                Text::new(cat)
                    .size(typography::BADGE)
                    .weight(if is_selected {
                        Weight::SemiBold
                    } else {
                        Weight::Medium
                    })
                    .color(if is_selected {
                        tokens.accent
                    } else {
                        tokens.text_secondary
                    })
                    .font(&tokens.font_sans),
            );
        filter_pills.push(Box::new(pill));
    }

    rows.push(Box::new(
        Row::new(filter_pills)
            .gap(6.0)
            .align(Align::Center)
            .width(Parent),
    ));

    let filtered: Vec<_> = binds
        .iter()
        .filter(|b| active_filter == "All" || b.category == active_filter)
        .collect();

    if filtered.is_empty() {
        rows.push(Box::new(
            Rectangle::new()
                .width(Parent)
                .height(64.0)
                .radius(CLAY_TILE_RADIUS)
                .fill(tokens.surface)
                .border(1.0, tokens.border_specular)
                .align_child(Align::Center, Align::Center)
                .child(
                    Text::new("No Niri keybindings found in conf.d/*.kdl")
                        .size(typography::BODY)
                        .color(tokens.text_muted)
                        .font(&tokens.font_sans),
                ),
        ));
        return Box::new(Column::new(rows).gap(8.0).width(Parent));
    }

    const CATEGORY_ORDER: &[&str] = &[
        "Shell & Apps",
        "Windows & Tiling",
        "Workspaces",
        "System & Media",
    ];

    for &cat_name in CATEGORY_ORDER {
        let cat_items: Vec<_> = filtered
            .iter()
            .copied()
            .filter(|b| b.category == cat_name)
            .collect();
        if cat_items.is_empty() {
            continue;
        }

        let cat_header = Rectangle::new()
            .width(Parent)
            .height(28.0)
            .padding(pad_sym(4.0, 4.0))
            .child(
                Row::new(vec![
                    Box::new(
                        Text::new(format!(
                            "{}  {}",
                            shortcut_category_icon(cat_name),
                            cat_name
                        ))
                        .size(typography::BODY)
                        .weight(Weight::SemiBold)
                        .color(tokens.accent)
                        .font(&tokens.font_sans),
                    ),
                    Box::new(
                        Text::new(format!("{} binds", cat_items.len()))
                            .size(typography::BADGE)
                            .color(tokens.text_muted)
                            .font(&tokens.font_mono),
                    ),
                ])
                .justify(amane::SpaceBetween)
                .align(Align::Center)
                .width(Parent),
            );
        rows.push(Box::new(cat_header));

        for bind in cat_items {
            let is_editing = editing_id.as_deref() == Some(bind.id.as_str());
            let bind_id = bind.id.clone();
            let current_key = bind.key.clone();
            let sublabel = format!(
                "{} · {}",
                truncate_ellipsis(bind.action.trim_end_matches(';'), 40),
                bind.file_name
            );

            if is_editing {
                let mut mod_chips: Vec<Box<dyn Widget>> = Vec::new();
                for &(modifier, chip_w) in &[
                    ("Ctrl", 52.0),
                    ("Mod", 52.0),
                    ("Alt", 48.0),
                    ("Shift", 64.0),
                ] {
                    let active = has_shortcut_modifier(&draft, modifier);
                    let chip = Rectangle::new()
                        .width(chip_w)
                        .height(26.0)
                        .radius(radius::SM)
                        .fill(if active {
                            tokens.surface_active
                        } else {
                            tokens.surface_elevated
                        })
                        .border(1.0, clay_border_color(tokens, active))
                        .padding(pad_sym(6.0, 0.0))
                        .cursor(Pointer)
                        .align_child(Align::Center, Align::Center)
                        .on_click(move |_| {
                            let next = {
                                let mut svc = SettingsService::write();
                                if let ShortcutEditState::Editing { ref mut draft, .. } =
                                    svc.shortcut_edit
                                {
                                    let updated = toggle_shortcut_modifier(draft, modifier);
                                    *draft = updated.clone();
                                    updated
                                } else {
                                    String::new()
                                }
                            };
                            TextInput::set_text("shortcut-key-input", &next);
                            amane::request_frame();
                        })
                        .child(
                            Text::new(modifier)
                                .size(typography::BADGE)
                                .weight(Weight::SemiBold)
                                .color(if active {
                                    tokens.accent
                                } else {
                                    tokens.text_secondary
                                })
                                .font(&tokens.font_mono),
                        );
                    mod_chips.push(Box::new(chip));
                }

                let save_id = bind_id.clone();
                let save_btn = Rectangle::new()
                    .width(58.0)
                    .height(28.0)
                    .radius(radius::SM)
                    .fill(tokens.accent)
                    .padding(pad_sym(10.0, 0.0))
                    .cursor(Pointer)
                    .align_child(Align::Center, Align::Center)
                    .on_click(move |_| {
                        let draft_now = match &SettingsService::read().shortcut_edit {
                            ShortcutEditState::Editing { draft, .. } => draft.clone(),
                            ShortcutEditState::Idle => String::new(),
                        };
                        commit_shortcut_edit(&save_id, &draft_now);
                    })
                    .child(
                        Text::new("Save")
                            .size(typography::BADGE)
                            .weight(Weight::SemiBold)
                            .color(tokens.text_on_accent)
                            .font(&tokens.font_sans),
                    );

                let cancel_btn = Rectangle::new()
                    .width(62.0)
                    .height(28.0)
                    .radius(radius::SM)
                    .fill(tokens.surface)
                    .border(1.0, tokens.border_hover)
                    .padding(pad_sym(10.0, 0.0))
                    .cursor(Pointer)
                    .align_child(Align::Center, Align::Center)
                    .on_click(move |_| {
                        cancel_shortcut_edit();
                    })
                    .child(
                        Text::new("Cancel")
                            .size(typography::BADGE)
                            .weight(Weight::Medium)
                            .color(tokens.text_primary)
                            .font(&tokens.font_sans),
                    );

                let submit_id = bind_id.clone();
                let input_box = Rectangle::new()
                    .width(410.0)
                    .height(32.0)
                    .radius(radius::SM)
                    .fill(tokens.surface_elevated)
                    .border(1.0, tokens.border_focus)
                    .padding(pad_sym(10.0, 0.0))
                    .align_child(Align::Start, Align::Center)
                    .child(
                        TextInput::new("shortcut-key-input")
                            .size(typography::SECONDARY)
                            .color(tokens.text_primary)
                            .placeholder("e.g. Mod+Shift+E")
                            .focused()
                            .on_change(|text| {
                                if let ShortcutEditState::Editing { ref mut draft, .. } =
                                    SettingsService::write().shortcut_edit
                                {
                                    *draft = text;
                                }
                            })
                            .on_submit(move |text| {
                                commit_shortcut_edit(&submit_id, &text);
                            }),
                    );

                let mut controls: Vec<Box<dyn Widget>> = Vec::new();
                controls.push(Box::new(input_box));
                controls.extend(mod_chips);

                let card = Rectangle::new()
                    .width(Parent)
                    .height(94.0)
                    .radius(CLAY_TILE_RADIUS)
                    .fill(tokens.surface_active)
                    .border(1.0, tokens.border_focus)
                    .padding(pad_sym(12.0, 10.0))
                    .child(
                        Column::new(vec![
                            Box::new(
                                Row::new(vec![
                                    Box::new(
                                        Text::new(truncate_ellipsis(&bind.description, 44))
                                            .size(typography::BODY)
                                            .weight(Weight::SemiBold)
                                            .color(tokens.text_primary)
                                            .font(&tokens.font_sans),
                                    ),
                                    Box::new(
                                        Row::new(vec![Box::new(save_btn), Box::new(cancel_btn)])
                                            .gap(6.0)
                                            .align(Align::Center),
                                    ),
                                ])
                                .justify(amane::SpaceBetween)
                                .align(Align::Center)
                                .width(Parent),
                            ),
                            Box::new(
                                Row::new(controls)
                                    .gap(6.0)
                                    .align(Align::Center)
                                    .width(Parent),
                            ),
                        ])
                        .gap(8.0)
                        .width(Parent),
                    );
                rows.push(Box::new(card));
            } else {
                let item = Rectangle::new()
                    .width(Parent)
                    .height(50.0)
                    .radius(CLAY_TILE_RADIUS)
                    .fill(tokens.surface)
                    .border(1.0, tokens.border_specular)
                    .padding(pad_sym(12.0, 6.0))
                    .child(
                        Row::new(vec![
                            Box::new(
                                Row::new(vec![
                                    Box::new(
                                        Text::new(shortcut_category_icon(&bind.category))
                                            .size(16.0)
                                            .color(tokens.accent)
                                            .font(&tokens.font_mono),
                                    ),
                                    Box::new(
                                        Column::new(vec![
                                            Box::new(
                                                Text::new(truncate_ellipsis(&bind.description, 46))
                                                    .size(typography::BODY)
                                                    .weight(Weight::Medium)
                                                    .color(tokens.text_primary)
                                                    .font(&tokens.font_sans),
                                            ),
                                            Box::new(
                                                Text::new(sublabel)
                                                    .size(typography::CAPTION)
                                                    .color(tokens.text_muted)
                                                    .font(&tokens.font_mono),
                                            ),
                                        ])
                                        .gap(2.0),
                                    ),
                                ])
                                .gap(10.0)
                                .align(Align::Center)
                                .width(418.0),
                            ),
                            Box::new(
                                Rectangle::new()
                                    .width(210.0)
                                    .height(30.0)
                                    .radius(radius::SM)
                                    .fill(tokens.surface_elevated)
                                    .border(1.0, tokens.border_specular)
                                    .padding(pad_sym(10.0, 0.0))
                                    .cursor(Pointer)
                                    .align_child(Align::Center, Align::Center)
                                    .on_click(move |_| {
                                        start_shortcut_edit(&bind_id, &current_key);
                                    })
                                    .child(
                                        Row::new(vec![
                                            Box::new(
                                                Text::new(truncate_ellipsis(&bind.key, 20))
                                                    .size(typography::BADGE)
                                                    .weight(Weight::SemiBold)
                                                    .color(tokens.accent)
                                                    .font(&tokens.font_mono),
                                            ),
                                            Box::new(
                                                Text::new("󰏫")
                                                    .size(12.0)
                                                    .color(tokens.text_muted)
                                                    .font(&tokens.font_mono),
                                            ),
                                        ])
                                        .justify(amane::SpaceBetween)
                                        .align(Align::Center)
                                        .width(Parent)
                                        .height(Parent),
                                    ),
                            ),
                        ])
                        .justify(amane::SpaceBetween)
                        .align(Align::Center)
                        .width(Parent),
                    );
                rows.push(Box::new(item));
            }
        }
    }

    Box::new(Column::new(rows).gap(6.0).width(Parent))
}

// ---------------------------------------------------------------------------
// 8. INPUT & PERIPHERALS TAB
// ---------------------------------------------------------------------------
