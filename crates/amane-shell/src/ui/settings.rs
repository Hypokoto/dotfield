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
use crate::ui::animation::panel_motion;
use crate::ui::components;
use crate::ui::modal_manager::{ModalManager, ModalType};
use crate::ui::tokens::{ThemeTokens, radius, spacing, typography};

const CLAY_TILE_RADIUS: f32 = 12.0;

#[inline]
fn clay_card_shadow() -> Shadow {
    Shadow::drop(Color::BLACK)
        .opacity(0.28)
        .blur(14.0)
        .offset(0.0, 5.0)
}

#[inline]
fn clay_inset_shadow() -> Shadow {
    Shadow::inner(Color::BLACK)
        .opacity(0.28)
        .blur(8.0)
        .offset(0.0, 2.0)
}

#[inline]
fn clay_border_color(tokens: &ThemeTokens, active: bool) -> Color {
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
fn pad(top: f32, right: f32, bottom: f32, left: f32) -> Padding {
    Padding {
        top,
        right,
        bottom,
        left,
    }
}

#[inline]
fn pad_all(v: f32) -> Padding {
    pad(v, v, v, v)
}

#[inline]
fn pad_sym(h: f32, v: f32) -> Padding {
    pad(v, h, v, h)
}

fn format_wallpaper_label(name: &str) -> String {
    if name.chars().count() > 22 {
        format!("{}…", name.chars().take(21).collect::<String>())
    } else {
        name.to_string()
    }
}

fn wallpaper_card_height(count: usize) -> f32 {
    let rows = count.div_ceil(3);
    56.0 + (rows as f32 * 38.0) + (rows.saturating_sub(1) as f32 * 8.0)
}

/// Packs widgets into rows of `cols` items and returns `(grid_column, total_grid_height)`.
fn adaptive_grid(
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

fn is_valid_hex_color(s: &str) -> bool {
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
    pub open: bool,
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
            open: false,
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
            power_profile: detect_power_profile(),
        }
    }

    fn interval() -> Duration {
        Duration::from_secs(3600)
    }
}

fn detect_power_profile() -> String {
    std::process::Command::new("powerprofilesctl")
        .arg("get")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "balanced".to_string())
}

fn set_power_profile(profile: &str) {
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

fn reset_section(cat: SettingsCategory) {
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

fn start_shortcut_edit(id: &str, current_key: &str) {
    TextInput::set_text("shortcut-key-input", current_key);
    let mut svc = SettingsService::write();
    svc.shortcut_edit = ShortcutEditState::Editing {
        id: id.to_string(),
        draft: current_key.to_string(),
    };
    svc.status_message = None;
    amane::request_frame();
}

fn cancel_shortcut_edit() -> bool {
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

fn commit_shortcut_edit(id: &str, raw_key: &str) {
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
    let mut svc = SettingsService::write();
    svc.open = true;
    drop(svc);
    ModalManager::open_exclusive(ModalType::Settings);
}

pub fn open_category(cat: SettingsCategory) {
    AppearanceService::refresh_wallpapers();
    NiriConfigService::refresh_shortcuts();
    let mut svc = SettingsService::write();
    svc.open = true;
    svc.selected = cat;
    svc.shortcut_edit = ShortcutEditState::Idle;
    drop(svc);
    amane::clear_focus();
    ModalManager::open_exclusive(ModalType::Settings);
}

pub fn close() {
    let mut svc = SettingsService::write();
    svc.open = false;
    svc.status_message = None;
    svc.shortcut_edit = ShortcutEditState::Idle;
    drop(svc);
    amane::clear_focus();
}

pub fn toggle() {
    let is_open = {
        let mut svc = SettingsService::write();
        svc.open = !svc.open;
        if !svc.open {
            svc.shortcut_edit = ShortcutEditState::Idle;
            svc.status_message = None;
        }
        svc.open
    };
    if is_open {
        AppearanceService::refresh_wallpapers();
        NiriConfigService::refresh_shortcuts();
        ModalManager::open_exclusive(ModalType::Settings);
    } else {
        amane::clear_focus();
    }
}

/// Renders the centered Layer::Overlay Settings window.
pub fn settings_overlay() -> LayerWindow {
    let manifest = ConfigService::read().manifest.clone();
    let svc = SettingsService::read();

    let is_open = svc.open;
    let motion = panel_motion("settings", is_open);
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
        .keyboard(if is_open {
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

fn render_appearance_tab(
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

fn render_shell_bar_tab(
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

fn render_display_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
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

fn render_workspaces_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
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

fn render_animations_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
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

fn render_window_rules_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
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

fn truncate_ellipsis(text: &str, max_chars: usize) -> String {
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

fn render_shortcuts_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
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

fn render_input_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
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

fn render_audio_bluetooth_tab(tokens: &ThemeTokens) -> Box<dyn Widget> {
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

fn render_system_power_tab(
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
        assert!(!SettingsService::read().open);
        toggle();
        assert!(SettingsService::read().open);
        close();
        assert!(!SettingsService::read().open);
    }

    #[test]
    fn test_settings_open_category() {
        let _lock = crate::ui::TEST_UI_MUTEX.lock().unwrap();
        open_category(SettingsCategory::Display);
        let svc = SettingsService::read();
        assert!(svc.open);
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
