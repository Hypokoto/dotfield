//! Settings window for Amane desktop shell.
//! Provides a unified, GPU-accelerated Settings experience with 10 categories,
//! live in-memory updates via `ConfigService::update_and_save()`,
//! and 0 Hz frame parking when closed.

use std::time::Duration;

use amane::{
    Align, Color, Column, Horizontal, Key, Keyboard, Layer, LayerWindow, Margin, OutputTarget,
    Padding, Parent, Pointer, Rectangle, Row, ScrollArea, Service, Shadow, Text, TextInput,
    Vertical, Weight, Widget, Zone,
};

use crate::config::ConfigService;
use crate::services::appearance::{AppearanceService, PROFILES};
use crate::services::display::DisplayTopologyService;
use crate::services::night_light::NightLightService;
use crate::services::niri_config::{
    NiriConfigService, has_shortcut_modifier, toggle_shortcut_modifier,
};
use crate::services::palettes::{PALETTE_FAMILIES, PALETTES};
use crate::services::telemetry::TelemetryService;
use crate::ui::components;
use crate::ui::modal_manager::{ModalManager, ModalType};
use crate::ui::tokens::{ThemeTokens, radius, spacing, typography};

pub(super) const CLAY_TILE_RADIUS: f32 = 12.0;

#[inline]
pub(super) fn clay_card_shadow() -> Shadow {
    Shadow::drop(Color::BLACK)
        .opacity(0.28)
        .blur(14.0)
        .offset(0.0, 5.0)
}

#[inline]
pub(super) fn clay_inset_shadow() -> Shadow {
    Shadow::inner(Color::BLACK)
        .opacity(0.28)
        .blur(8.0)
        .offset(0.0, 2.0)
}

#[inline]
pub(super) fn clay_border_color(tokens: &ThemeTokens, active: bool) -> Color {
    if active {
        tokens.border_focus
    } else {
        tokens.border_specular
    }
}

pub const SETTINGS_WIDTH: f32 = 940.0;
pub const SETTINGS_HEIGHT: f32 = 660.0;
pub const SIDEBAR_WIDTH: f32 = 230.0;
pub const DETAIL_WIDTH: f32 = 710.0; // 940 - 230

#[inline]
pub(super) fn pad(top: f32, right: f32, bottom: f32, left: f32) -> Padding {
    Padding {
        top,
        right,
        bottom,
        left,
    }
}

#[inline]
pub(super) fn pad_all(v: f32) -> Padding {
    pad(v, v, v, v)
}

#[inline]
pub(super) fn pad_sym(h: f32, v: f32) -> Padding {
    pad(v, h, v, h)
}

pub(super) fn format_wallpaper_label(name: &str) -> String {
    if name.chars().count() > 22 {
        format!("{}…", name.chars().take(21).collect::<String>())
    } else {
        name.to_string()
    }
}

pub(super) fn wallpaper_card_height(count: usize) -> f32 {
    let rows = count.div_ceil(3);
    56.0 + (rows as f32 * 38.0) + (rows.saturating_sub(1) as f32 * 8.0)
}

/// Packs widgets into rows of `cols` items and returns `(grid_column, total_grid_height)`.
pub(super) fn adaptive_grid(
    items: Vec<Box<dyn Widget>>,
    cols: usize,
    row_h: f32,
    gap: f32,
) -> (Box<dyn Widget>, f32) {
    let cols = cols.max(1);
    let mut grid_rows: Vec<Box<dyn Widget>> = Vec::new();
    let mut row_items: Vec<Box<dyn Widget>> = Vec::new();
    for item in items {
        row_items.push(item);
        if row_items.len() == cols {
            grid_rows.push(Box::new(Row::new(std::mem::take(&mut row_items)).gap(gap)));
        }
    }
    if !row_items.is_empty() {
        grid_rows.push(Box::new(Row::new(row_items).gap(gap)));
    }
    let num_rows = grid_rows.len();
    let total_h = if num_rows == 0 {
        0.0
    } else {
        (num_rows as f32 * row_h) + (num_rows.saturating_sub(1) as f32 * gap)
    };
    (Box::new(Column::new(grid_rows).gap(gap)), total_h)
}

pub(super) fn is_valid_hex_color(s: &str) -> bool {
    let hex = s.trim();
    if !hex.starts_with('#') {
        return false;
    }
    let digits = &hex[1..];
    (digits.len() == 6 || digits.len() == 8) && digits.chars().all(|c| c.is_ascii_hexdigit())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsCategory {
    #[default]
    Appearance,
    Display,
    ShellBar,
    Workspaces,
    Animations,
    WindowRules,
    Shortcuts,
    Input,
    AudioBluetooth,
    SystemPower,
}

impl SettingsCategory {
    pub const ALL: &[SettingsCategory] = &[
        SettingsCategory::Appearance,
        SettingsCategory::Display,
        SettingsCategory::ShellBar,
        SettingsCategory::Workspaces,
        SettingsCategory::Animations,
        SettingsCategory::WindowRules,
        SettingsCategory::Shortcuts,
        SettingsCategory::Input,
        SettingsCategory::AudioBluetooth,
        SettingsCategory::SystemPower,
    ];

    pub fn id(&self) -> &'static str {
        match self {
            Self::Appearance => "appearance",
            Self::Display => "display",
            Self::ShellBar => "shell-bar",
            Self::Workspaces => "workspaces",
            Self::Animations => "animations",
            Self::WindowRules => "window-rules",
            Self::Shortcuts => "shortcuts",
            Self::Input => "input",
            Self::AudioBluetooth => "audio-bluetooth",
            Self::SystemPower => "system-power",
        }
    }

    pub fn scroll_id(&self) -> &'static str {
        match self {
            Self::Appearance => "settings_scroll_appearance",
            Self::Display => "settings_scroll_display",
            Self::ShellBar => "settings_scroll_shell_bar",
            Self::Workspaces => "settings_scroll_workspaces",
            Self::Animations => "settings_scroll_animations",
            Self::WindowRules => "settings_scroll_window_rules",
            Self::Shortcuts => "settings_scroll_shortcuts",
            Self::Input => "settings_scroll_input",
            Self::AudioBluetooth => "settings_scroll_audio_bt",
            Self::SystemPower => "settings_scroll_system_power",
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Display => "Display & Night Light",
            Self::ShellBar => "Shell & Bar",
            Self::Workspaces => "Workspaces",
            Self::Animations => "Animations",
            Self::WindowRules => "Window Rules",
            Self::Shortcuts => "Keyboard Shortcuts",
            Self::Input => "Input & Peripherals",
            Self::AudioBluetooth => "Audio & Bluetooth",
            Self::SystemPower => "System & Power",
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            Self::Appearance => "󰔎",
            Self::Display => "󰍹",
            Self::ShellBar => "󰒓",
            Self::Workspaces => "󰨇",
            Self::Animations => "󰑐",
            Self::WindowRules => "󰖲",
            Self::Shortcuts => "󰌌",
            Self::Input => "󰍽",
            Self::AudioBluetooth => "󰕾",
            Self::SystemPower => "󰐥",
        }
    }

    pub fn subtitle(&self) -> &'static str {
        match self {
            Self::Appearance => "Themes, colors, shell style, and fonts",
            Self::Display => "Monitors, resolution, scaling, and night light",
            Self::ShellBar => "Bar position, height, dock, and timeouts",
            Self::Workspaces => "Columns, workspace labels, and gaps",
            Self::Animations => "Spring curves, speeds, and window shaders",
            Self::WindowRules => "Tiling defaults, floating, and opacity rules",
            Self::Shortcuts => "Niri compositor and desktop hotkeys",
            Self::Input => "Keyboard layouts, touchpad gestures, and mouse",
            Self::AudioBluetooth => "Default sinks, sources, and paired devices",
            Self::SystemPower => "Power profiles, idle locks, and system info",
        }
    }

    pub fn from_str_loose(s: &str) -> Option<Self> {
        let clean = s.trim().to_lowercase();
        match clean.as_str() {
            "appearance" | "theme" | "colors" | "style" | "wallpaper" => Some(Self::Appearance),
            "display" | "monitors" | "outputs" | "nightlight" | "night-light" => {
                Some(Self::Display)
            }
            "shell" | "bar" | "shell-bar" | "dock" => Some(Self::ShellBar),
            "workspaces" | "workspace" => Some(Self::Workspaces),
            "animations" | "animation" => Some(Self::Animations),
            "rules" | "window-rules" | "windows" => Some(Self::WindowRules),
            "shortcuts" | "binds" | "keys" | "keybinds" => Some(Self::Shortcuts),
            "input" | "keyboard" | "touchpad" | "mouse" => Some(Self::Input),
            "audio" | "bluetooth" | "sound" => Some(Self::AudioBluetooth),
            "system" | "power" | "info" | "about" => Some(Self::SystemPower),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ShortcutEditState {
    #[default]
    Idle,
    Editing {
        id: String,
        draft: String,
    },
}

pub struct SettingsService {
    pub selected: SettingsCategory,
    pub search_query: String,
    pub status_message: Option<(String, bool)>,
    pub shortcut_edit: ShortcutEditState,
    pub shortcut_filter: String,
    pub custom_bg: String,
    pub custom_surface: String,
    pub custom_accent: String,
    pub custom_text: String,
    pub custom_scheme_error: Option<String>,
    pub profile_name_draft: String,
    pub sunrise_draft: String,
    pub sunset_draft: String,
    pub power_profile: String,
}

impl Service for SettingsService {
    fn new() -> Self {
        let manifest = &ConfigService::read().manifest;
        let pal = &manifest.palette;
        Self {
            selected: SettingsCategory::Appearance,
            search_query: String::new(),
            status_message: None,
            shortcut_edit: ShortcutEditState::Idle,
            shortcut_filter: "All".to_string(),
            custom_bg: pal.background.clone(),
            custom_surface: pal.surface.clone(),
            custom_accent: pal.accent.clone(),
            custom_text: pal.foreground.clone(),
            custom_scheme_error: None,
            profile_name_draft: String::new(),
            sunrise_draft: manifest.night_light.sunrise.clone(),
            sunset_draft: manifest.night_light.sunset.clone(),
            power_profile: "balanced".to_string(),
        }
    }

    fn interval() -> Duration {
        Duration::from_secs(3600)
    }
}

pub(super) fn refresh_power_profile() {
    std::thread::spawn(|| {
        let profile = detect_power_profile();
        let mut svc = SettingsService::write();
        if svc.power_profile != profile {
            svc.power_profile = profile;
            amane::request_frame();
        }
    });
}

pub(super) fn detect_power_profile() -> String {
    std::process::Command::new("powerprofilesctl")
        .arg("get")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "balanced".to_string())
}

pub(super) fn set_power_profile(profile: &str) {
    let ok = std::process::Command::new("powerprofilesctl")
        .args(["set", profile])
        .status()
        .is_ok_and(|s| s.success());
    let mut svc = SettingsService::write();
    if ok {
        svc.power_profile = profile.to_string();
        svc.status_message = Some((format!("Power profile set to {profile}"), false));
    } else {
        svc.status_message = Some((
            "powerprofilesctl unavailable or failed to switch profile".to_string(),
            true,
        ));
    }
    amane::request_frame();
}

pub(super) fn reset_section(cat: SettingsCategory) {
    match cat {
        SettingsCategory::Appearance => {
            AppearanceService::apply_rice_profile(&PROFILES[0]);
            let pal = &ConfigService::read().manifest.palette;
            let mut svc = SettingsService::write();
            svc.custom_bg = pal.background.clone();
            svc.custom_surface = pal.surface.clone();
            svc.custom_accent = pal.accent.clone();
            svc.custom_text = pal.foreground.clone();
            svc.custom_scheme_error = None;
            svc.status_message = Some((
                "Reset Appearance to Cyber Synthwave defaults".to_string(),
                false,
            ));
        }
        SettingsCategory::Display => {
            let def = crate::config::NightLightSettings::default();
            let _ = ConfigService::update_and_save(|m| {
                m.night_light = def.clone();
            });
            NightLightService::sync_with_manifest();
            let mut svc = SettingsService::write();
            svc.sunrise_draft = def.sunrise;
            svc.sunset_draft = def.sunset;
            svc.status_message =
                Some(("Reset Night Light settings to defaults".to_string(), false));
        }
        SettingsCategory::ShellBar => {
            let def = crate::config::ShellManifest::default();
            let _ = ConfigService::update_and_save(|m| {
                m.bar = def.bar.clone();
            });
            SettingsService::write().status_message =
                Some(("Reset Shell & Bar settings to defaults".to_string(), false));
        }
        SettingsCategory::Workspaces => {
            let def = crate::services::niri_config::NiriSettingsState::default();
            let _ = NiriConfigService::update_and_validate(|cfg| {
                cfg.gaps = def.gaps;
                cfg.default_column_width = def.default_column_width;
                cfg.center_focused_column = def.center_focused_column;
            });
            SettingsService::write().status_message = Some((
                "Reset Workspaces & Layout settings to defaults".to_string(),
                false,
            ));
        }
        SettingsCategory::Animations => {
            let def = crate::services::niri_config::NiriSettingsState::default();
            let _ = NiriConfigService::update_and_validate(|cfg| {
                cfg.animations_enabled = def.animations_enabled;
                cfg.animation_duration_ms = def.animation_duration_ms;
                cfg.animation_curve = def.animation_curve;
            });
            SettingsService::write().status_message =
                Some(("Reset Animations to defaults".to_string(), false));
        }
        SettingsCategory::WindowRules => {
            let def = crate::services::niri_config::NiriSettingsState::default();
            let _ = NiriConfigService::update_and_validate(|cfg| {
                cfg.border_width = def.border_width;
                cfg.corner_radius = def.corner_radius;
                cfg.active_window_opacity = def.active_window_opacity;
            });
            SettingsService::write().status_message =
                Some(("Reset Window Rules to defaults".to_string(), false));
        }
        SettingsCategory::Input => {
            let def = crate::services::niri_config::NiriSettingsState::default();
            let _ = NiriConfigService::update_and_validate(|cfg| {
                cfg.natural_scroll = def.natural_scroll;
                cfg.tap_to_click = def.tap_to_click;
                cfg.dwt = def.dwt;
                cfg.repeat_delay = def.repeat_delay;
                cfg.repeat_rate = def.repeat_rate;
                cfg.mouse_accel_speed = def.mouse_accel_speed;
            });
            SettingsService::write().status_message =
                Some(("Reset Input & Peripherals to defaults".to_string(), false));
        }
        SettingsCategory::SystemPower => {
            let def = crate::config::ShellManifest::default();
            let _ = ConfigService::update_and_save(|m| {
                m.osd = def.osd.clone();
            });
            SettingsService::write().status_message =
                Some(("Reset System & Power timers to defaults".to_string(), false));
        }
        SettingsCategory::Shortcuts => {
            NiriConfigService::refresh_shortcuts();
            SettingsService::write().status_message =
                Some(("Reloaded Niri shortcuts from disk".to_string(), false));
        }
        SettingsCategory::AudioBluetooth => {
            SettingsService::write().status_message =
                Some(("Audio & Bluetooth use live system state".to_string(), false));
        }
    }
    amane::request_frame();
}

pub(super) fn start_shortcut_edit(id: &str, current_key: &str) {
    TextInput::set_text("shortcut-key-input", current_key);
    let mut svc = SettingsService::write();
    svc.shortcut_edit = ShortcutEditState::Editing {
        id: id.to_string(),
        draft: current_key.to_string(),
    };
    svc.status_message = None;
    amane::request_frame();
}

pub(super) fn cancel_shortcut_edit() -> bool {
    let was_editing = {
        let mut svc = SettingsService::write();
        let active = matches!(svc.shortcut_edit, ShortcutEditState::Editing { .. });
        svc.shortcut_edit = ShortcutEditState::Idle;
        active
    };
    if was_editing {
        amane::clear_focus();
        amane::request_frame();
    }
    was_editing
}

pub(super) fn commit_shortcut_edit(id: &str, raw_key: &str) {
    match NiriConfigService::update_shortcut_key(id, raw_key) {
        Ok(msg) => {
            let mut svc = SettingsService::write();
            svc.shortcut_edit = ShortcutEditState::Idle;
            svc.status_message = Some((msg, false));
            amane::clear_focus();
            amane::request_frame();
        }
        Err(err) => {
            let mut svc = SettingsService::write();
            svc.status_message = Some((err, true));
            amane::request_frame();
        }
    }
}

pub fn open() {
    AppearanceService::refresh_wallpapers();
    NiriConfigService::refresh_shortcuts();
    refresh_power_profile();
    ModalManager::open_exclusive(ModalType::Settings);
}

pub fn open_category(cat: SettingsCategory) {
    AppearanceService::refresh_wallpapers();
    NiriConfigService::refresh_shortcuts();
    refresh_power_profile();
    {
        let mut svc = SettingsService::write();
        svc.selected = cat;
        svc.shortcut_edit = ShortcutEditState::Idle;
    }
    amane::clear_focus();
    ModalManager::open_exclusive(ModalType::Settings);
}

pub fn close() {
    {
        let mut svc = SettingsService::write();
        svc.status_message = None;
        svc.shortcut_edit = ShortcutEditState::Idle;
    }
    amane::clear_focus();
    ModalManager::close(ModalType::Settings);
}

pub fn toggle() {
    let was_open = ModalManager::is_open(ModalType::Settings);
    if was_open {
        close();
    } else {
        open();
    }
}

/// Renders the centered Layer::Overlay Settings window.
pub fn settings_overlay() -> LayerWindow {
    let motion = crate::ui::modal_manager::modal_motion(ModalType::Settings);
    if !motion.visible {
        return LayerWindow::new()
            .width(1.0)
            .height(1.0)
            .target_output(OutputTarget::Active)
            .layer(Layer::Overlay)
            .visible(false)
            .namespace("dotfield-shell-settings")
            .child(Rectangle::new().width(Parent).height(Parent));
    }

    let manifest = ConfigService::read().manifest.clone();
    let svc = SettingsService::read();
    let tokens = ThemeTokens::from_manifest(&manifest);
    let selected_cat = svc.selected;
    let search = svc.search_query.trim().to_lowercase();

    // 1. Sidebar Navigation
    let mut nav_items: Vec<Box<dyn Widget>> = Vec::new();

    // Interactive sidebar search input
    let search_badge = Rectangle::new()
        .width(Parent)
        .height(34.0)
        .radius(CLAY_TILE_RADIUS)
        .fill(tokens.surface_elevated)
        .border(1.0, tokens.border_specular)
        .shadow(clay_inset_shadow())
        .padding(pad_sym(10.0, 0.0))
        .align_child(Align::Start, Align::Center)
        .child(
            Row::new(vec![
                Box::new(
                    Text::new("󰍉")
                        .size(13.0)
                        .color(tokens.text_muted)
                        .font(&tokens.font_mono)
                        .tight(),
                ),
                Box::new(
                    TextInput::new("settings-search-input")
                        .width(Parent)
                        .placeholder("Filter settings...")
                        .size(typography::SECONDARY)
                        .color(tokens.text_primary)
                        .on_change(|q| {
                            SettingsService::write().search_query = q;
                            amane::request_frame();
                        }),
                ),
            ])
            .gap(spacing::GAP_SM)
            .align(Align::Center)
            .width(Parent),
        );
    nav_items.push(Box::new(search_badge));

    // Category pills
    for &cat in SettingsCategory::ALL {
        if !search.is_empty()
            && !cat.name().to_lowercase().contains(&search)
            && !cat.subtitle().to_lowercase().contains(&search)
        {
            continue;
        }

        let is_active = cat == selected_cat;
        let (pill_bg, pill_border) = if is_active {
            (tokens.surface_active, tokens.border_focus)
        } else {
            (Color::TRANSPARENT, Color::TRANSPARENT)
        };

        let cat_row = Rectangle::new()
            .width(Parent)
            .height(38.0)
            .radius(CLAY_TILE_RADIUS)
            .fill(pill_bg)
            .border(1.0, pill_border)
            .cursor(Pointer)
            .padding(pad_sym(12.0, 7.0))
            .on_click(move |_| {
                {
                    let mut s = SettingsService::write();
                    s.selected = cat;
                    s.shortcut_edit = ShortcutEditState::Idle;
                    s.status_message = None;
                }
                amane::clear_focus();
                if cat == SettingsCategory::Shortcuts {
                    NiriConfigService::refresh_shortcuts();
                }
            })
            .child(
                Row::new(vec![
                    Box::new(
                        Rectangle::new()
                            .width(3.0)
                            .height(14.0)
                            .radius(radius::PILL)
                            .fill(if is_active {
                                tokens.accent
                            } else {
                                Color::TRANSPARENT
                            }),
                    ),
                    Box::new(
                        Text::new(cat.icon())
                            .size(14.0)
                            .color(if is_active {
                                tokens.accent
                            } else {
                                tokens.text_muted
                            })
                            .font(&tokens.font_mono)
                            .tight(),
                    ),
                    Box::new(
                        Text::new(cat.name())
                            .size(typography::BODY)
                            .weight(if is_active {
                                Weight::SemiBold
                            } else {
                                Weight::Regular
                            })
                            .color(if is_active {
                                tokens.text_primary
                            } else {
                                tokens.text_secondary
                            })
                            .font(&tokens.font_sans),
                    ),
                ])
                .gap(spacing::GAP_SM)
                .align(Align::Center),
            );

        nav_items.push(Box::new(cat_row));
    }

    let sidebar = Rectangle::new()
        .width(SIDEBAR_WIDTH - 1.0)
        .height(Parent)
        .radius_top_left(radius::LG)
        .radius_bottom_left(radius::LG)
        .fill(tokens.surface)
        .padding(pad_all(14.0))
        .child(
            Column::new(vec![
                Box::new(
                    Row::new(vec![
                        Box::new(
                            Text::new("󰒓")
                                .size(16.0)
                                .color(tokens.accent)
                                .font(&tokens.font_mono)
                                .tight(),
                        ),
                        Box::new(
                            Text::new("Settings")
                                .size(typography::TITLE_SM)
                                .weight(Weight::SemiBold)
                                .color(tokens.text_primary)
                                .font(&tokens.font_sans),
                        ),
                    ])
                    .gap(spacing::GAP_SM)
                    .align(Align::Center),
                ),
                Box::new(
                    Rectangle::new()
                        .width(Parent)
                        .height(1.0)
                        .fill(tokens.border_specular),
                ),
                Box::new(Column::new(nav_items).gap(6.0).width(Parent)),
            ])
            .gap(12.0)
            .width(Parent),
        );

    // 2. Right Detail Pane
    let header_card = components::modal_header(
        selected_cat.icon(),
        selected_cat.name(),
        Some(selected_cat.subtitle()),
        &tokens,
        close,
    );

    let header_status = SettingsService::read().status_message.clone();
    let status_widget: Box<dyn Widget> = if let Some((msg, is_err)) = header_status {
        Box::new(
            Text::new(msg)
                .size(typography::CAPTION)
                .color(if is_err {
                    tokens.danger
                } else {
                    tokens.success
                })
                .font(&tokens.font_sans),
        )
    } else {
        Box::new(
            Text::new(format!("Section: {}", selected_cat.name()))
                .size(typography::CAPTION)
                .color(tokens.text_muted)
                .font(&tokens.font_sans),
        )
    };

    let reset_section_btn = Rectangle::new()
        .width(116.0)
        .height(26.0)
        .radius(radius::PILL)
        .fill(tokens.surface_elevated)
        .border(1.0, tokens.border_specular)
        .padding(pad_sym(10.0, 0.0))
        .align_child(Align::Center, Align::Center)
        .cursor(Pointer)
        .on_click(move |_| reset_section(selected_cat))
        .child(
            Text::new("Reset Section")
                .size(typography::CAPTION)
                .weight(Weight::Medium)
                .color(tokens.text_secondary)
                .font(&tokens.font_sans),
        );

    let action_bar = Row::new(vec![status_widget, Box::new(reset_section_btn)])
        .justify(amane::SpaceBetween)
        .align(Align::Center)
        .width(Parent);

    let detail_content = match selected_cat {
        SettingsCategory::Appearance => render_appearance_tab(&manifest, &tokens),
        SettingsCategory::Display => render_display_tab(&tokens),
        SettingsCategory::ShellBar => render_shell_bar_tab(&manifest, &tokens),
        SettingsCategory::Workspaces => render_workspaces_tab(&tokens),
        SettingsCategory::Animations => render_animations_tab(&tokens),
        SettingsCategory::WindowRules => render_window_rules_tab(&tokens),
        SettingsCategory::Shortcuts => render_shortcuts_tab(&tokens),
        SettingsCategory::Input => render_input_tab(&tokens),
        SettingsCategory::AudioBluetooth => render_audio_bluetooth_tab(&tokens),
        SettingsCategory::SystemPower => render_system_power_tab(&manifest, &tokens),
    };

    let detail_pane = Rectangle::new()
        .width(DETAIL_WIDTH)
        .height(Parent)
        .radius_top_right(radius::LG)
        .radius_bottom_right(radius::LG)
        .fill(tokens.bg)
        .padding(pad_all(18.0))
        .child(
            Column::new(vec![
                Box::new(header_card),
                Box::new(action_bar),
                Box::new(
                    Rectangle::new()
                        .width(Parent)
                        .height(1.0)
                        .fill(tokens.border_specular),
                ),
                Box::new(
                    ScrollArea::new(selected_cat.scroll_id(), Column::new(vec![detail_content]))
                        .width(Parent)
                        .height(Parent),
                ),
            ])
            .gap(12.0)
            .width(Parent)
            .height(Parent),
        );

    let sidebar_divider = Rectangle::new()
        .width(1.0)
        .height(Parent)
        .fill(tokens.border_specular);

    let body = Row::new(vec![
        Box::new(sidebar),
        Box::new(sidebar_divider),
        Box::new(detail_pane),
    ])
    .width(Parent)
    .height(Parent);

    let window_shell = Rectangle::new()
        .width(SETTINGS_WIDTH)
        .height(SETTINGS_HEIGHT)
        .radius(radius::LG)
        .fill(tokens.bg)
        .border(1.0, tokens.border_specular)
        .shadow(
            Shadow::drop(Color::BLACK)
                .opacity(0.45)
                .blur(26.0)
                .offset(0.0, 10.0),
        )
        .child(body);

    let motion_shell = motion.apply_centered_modal(window_shell);

    LayerWindow::new()
        .width(SETTINGS_WIDTH)
        .height(SETTINGS_HEIGHT)
        .target_output(OutputTarget::Active)
        .anchor_vertical(Vertical::Middle)
        .anchor_horizontal(Horizontal::Middle)
        .margin(Margin {
            top: 0,
            bottom: 0,
            left: 0,
            right: 0,
        })
        .layer(Layer::Overlay)
        .keyboard(if ModalManager::is_open(ModalType::Settings) {
            Keyboard::OnDemand
        } else {
            Keyboard::None
        })
        .on_key(|key| {
            if key == Key::Escape && !cancel_shortcut_edit() {
                close();
            }
        })
        .space(Zone::Ignore)
        .visible(motion.visible)
        .namespace("dotfield-shell-settings")
        .child(motion_shell)
}

// ---------------------------------------------------------------------------
// TAB RENDERERS (Appearance, Shell & Bar, Placeholders)
// ---------------------------------------------------------------------------

mod appearance;
mod display;
mod niri_tabs;
mod shell_bar;
mod shortcuts;
mod system;

use appearance::render_appearance_tab;
use display::render_display_tab;
use niri_tabs::{
    render_animations_tab, render_input_tab, render_window_rules_tab, render_workspaces_tab,
};
use shell_bar::render_shell_bar_tab;
use shortcuts::{render_shortcuts_tab, truncate_ellipsis};
use system::{render_audio_bluetooth_tab, render_system_power_tab};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_category_parsing() {
        assert_eq!(
            SettingsCategory::from_str_loose("appearance"),
            Some(SettingsCategory::Appearance)
        );
        assert_eq!(
            SettingsCategory::from_str_loose("theme"),
            Some(SettingsCategory::Appearance)
        );
        assert_eq!(
            SettingsCategory::from_str_loose("display"),
            Some(SettingsCategory::Display)
        );
        assert_eq!(
            SettingsCategory::from_str_loose("shell"),
            Some(SettingsCategory::ShellBar)
        );
        assert_eq!(
            SettingsCategory::from_str_loose("workspaces"),
            Some(SettingsCategory::Workspaces)
        );
        assert_eq!(
            SettingsCategory::from_str_loose("shortcuts"),
            Some(SettingsCategory::Shortcuts)
        );
        assert_eq!(SettingsCategory::from_str_loose("unknown-section"), None);
    }

    #[test]
    fn test_settings_toggle_and_close() {
        let _lock = crate::ui::TEST_UI_MUTEX.lock().unwrap();
        close();
        assert!(!ModalManager::is_open(ModalType::Settings));
        toggle();
        assert!(ModalManager::is_open(ModalType::Settings));
        close();
        assert!(!ModalManager::is_open(ModalType::Settings));
    }

    #[test]
    fn test_settings_open_category() {
        let _lock = crate::ui::TEST_UI_MUTEX.lock().unwrap();
        open_category(SettingsCategory::Display);
        assert!(ModalManager::is_open(ModalType::Settings));
        let svc = SettingsService::read();
        assert_eq!(svc.selected, SettingsCategory::Display);
        drop(svc);
        close();
    }

    #[test]
    fn test_wallpaper_grid_helpers_scale_beyond_six() {
        assert_eq!(wallpaper_card_height(3), 94.0);
        assert_eq!(wallpaper_card_height(6), 140.0);
        assert_eq!(wallpaper_card_height(7), 186.0);
        assert_eq!(wallpaper_card_height(11), 232.0);
        assert_eq!(format_wallpaper_label("W1.jpeg"), "W1.jpeg");
        assert_eq!(
            format_wallpaper_label("pixiewall-hk4uww-3840x2160.jpg"),
            "pixiewall-hk4uww-3840…"
        );
    }

    #[test]
    fn test_shortcut_edit_lifecycle() {
        let _lock = crate::ui::TEST_UI_MUTEX.lock().unwrap();
        open_category(SettingsCategory::Shortcuts);
        assert!(!cancel_shortcut_edit());

        start_shortcut_edit("08-binds.kdl:10", "Mod+E");
        {
            let svc = SettingsService::read();
            assert_eq!(
                svc.shortcut_edit,
                ShortcutEditState::Editing {
                    id: "08-binds.kdl:10".to_string(),
                    draft: "Mod+E".to_string(),
                }
            );
        }

        assert!(cancel_shortcut_edit());
        assert_eq!(
            SettingsService::read().shortcut_edit,
            ShortcutEditState::Idle
        );
        assert!(!cancel_shortcut_edit());
        close();
    }
}
