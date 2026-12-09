use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use amane::{
    Align, Column, Horizontal, Key, Keyboard, Layer, LayerWindow, Margin, OutputTarget, Parent,
    Rectangle, Service, Text, Vertical, Widget, Zone,
};
use niri_ipc::{ConfiguredMode, ConfiguredPosition, ModeToSet, OutputAction, PositionToSet};

use crate::config::ConfigService;
use crate::services::niri::NiriService;
use crate::ui::tokens::{ThemeTokens, radius, spacing};

static DRM_WAKE_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone)]
pub struct DisplayPreset {
    pub id: &'static str,
    pub icon: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
}

pub static PRESETS: &[DisplayPreset] = &[
    DisplayPreset {
        id: "144hz",
        icon: "󰍹",
        title: "144Hz High Performance",
        subtitle: "eDP-1: 1920x1080 @ 144Hz (Gaming)",
    },
    DisplayPreset {
        id: "60hz",
        icon: "󰌢",
        title: "60Hz Battery Saver",
        subtitle: "eDP-1: 1920x1080 @ 60Hz (Battery)",
    },
    DisplayPreset {
        id: "extend-right",
        icon: "󰍺",
        title: "Extend Display (Right)",
        subtitle: "Extend external display right of eDP-1",
    },
    DisplayPreset {
        id: "mirror",
        icon: "󰍺",
        title: "Mirror Display",
        subtitle: "Overlay external display at 0,0",
    },
    DisplayPreset {
        id: "laptop-only",
        icon: "󰍹",
        title: "Laptop Screen Only",
        subtitle: "Enable eDP-1, power down external",
    },
    DisplayPreset {
        id: "clamshell",
        icon: "󰍺",
        title: "External Screen Only",
        subtitle: "Disable eDP-1, route to external",
    },
    DisplayPreset {
        id: "auto",
        icon: "󰑐",
        title: "Auto Layout",
        subtitle: "Enable all connected displays at native layout",
    },
];

pub struct DisplayConfigService {
    pub selected: usize,
    pub hover_index: Option<usize>,
    pub status_message: Option<String>,
}

impl Service for DisplayConfigService {
    fn new() -> Self {
        Self {
            selected: 0,
            hover_index: None,
            status_message: None,
        }
    }

    fn interval() -> Duration {
        Duration::from_secs(3600)
    }
}

fn is_drm_card_name(name: &str) -> bool {
    name.strip_prefix("card")
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

fn find_suspended_drm_nodes(drm_class_dir: &Path, dev_dri_dir: &Path) -> Vec<Vec<PathBuf>> {
    let Ok(entries) = std::fs::read_dir(drm_class_dir) else {
        return Vec::new();
    };

    let mut groups = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !is_drm_card_name(name) {
            continue;
        }

        let status_path = path.join("device/power/runtime_status");
        let Ok(status) = std::fs::read_to_string(status_path) else {
            continue;
        };
        if status.trim() != "suspended" {
            continue;
        }

        let mut candidates = vec![dev_dri_dir.join(name)];
        if let Ok(drm_nodes) = std::fs::read_dir(path.join("device/drm")) {
            let mut renders: Vec<PathBuf> = drm_nodes
                .flatten()
                .filter_map(|node| {
                    let n = node.file_name();
                    let s = n.to_str()?;
                    s.starts_with("renderD").then(|| dev_dri_dir.join(s))
                })
                .collect();
            renders.sort();
            candidates.extend(renders);
        }
        groups.push(candidates);
    }

    groups
}

fn wake_suspended_drm_devices() -> (Vec<std::fs::File>, Vec<PathBuf>) {
    let groups = find_suspended_drm_nodes(Path::new("/sys/class/drm"), Path::new("/dev/dri"));
    let mut held_fds = Vec::new();
    let mut status_paths = Vec::new();
    for candidates in groups {
        let mut opened = false;
        for node in &candidates {
            if let Ok(file) = std::fs::File::open(node) {
                held_fds.push(file);
                opened = true;
                break;
            }
        }
        if opened
            && let Some(card_name) = candidates
                .first()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
        {
            status_paths.push(
                Path::new("/sys/class/drm")
                    .join(card_name)
                    .join("device/power/runtime_status"),
            );
        }
    }
    (held_fds, status_paths)
}

fn trigger_drm_connector_reads() {
    let Ok(entries) = std::fs::read_dir("/sys/class/drm") else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(name) = path.file_name().and_then(|n| n.to_str())
            && name.contains('-')
        {
            let _ = std::fs::read_to_string(path.join("status"));
        }
    }
}

fn probe_suspended_drm_and_wait() -> bool {
    let (_held_fds, status_paths) = wake_suspended_drm_devices();
    if _held_fds.is_empty() {
        return false;
    }

    let deadline = std::time::Instant::now() + Duration::from_millis(800);
    while std::time::Instant::now() < deadline {
        let any_suspended = status_paths.iter().any(|p| {
            std::fs::read_to_string(p)
                .map(|s| s.trim() == "suspended")
                .unwrap_or(false)
        });
        if !any_suspended {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    trigger_drm_connector_reads();
    std::thread::sleep(Duration::from_millis(200));
    true
}

fn spawn_drm_wake_probe() {
    if DRM_WAKE_IN_FLIGHT
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }

    std::thread::spawn(|| {
        struct ClearOnDrop;
        impl Drop for ClearOnDrop {
            fn drop(&mut self) {
                DRM_WAKE_IN_FLIGHT.store(false, Ordering::Release);
            }
        }
        let _guard = ClearOnDrop;

        if probe_suspended_drm_and_wait() {
            let (_, externals, _) = collect_outputs();
            let msg = if externals.is_empty() {
                "Probed external GPU · No external monitor detected".to_string()
            } else {
                format!("External display ready: {}", externals.join(", "))
            };
            if crate::ui::modal_manager::ModalManager::is_open(
                crate::ui::modal_manager::ModalType::DisplayConfig,
            ) {
                DisplayConfigService::write().status_message = Some(msg);
                amane::request_frame();
            }
        }
    });
}

pub fn toggle() {
    {
        let mut svc = DisplayConfigService::write();
        svc.selected = 0;
        svc.hover_index = None;
        svc.status_message = None;
    }
    crate::ui::modal_manager::ModalManager::toggle(
        crate::ui::modal_manager::ModalType::DisplayConfig,
    );
    if crate::ui::modal_manager::ModalManager::is_open(
        crate::ui::modal_manager::ModalType::DisplayConfig,
    ) {
        spawn_drm_wake_probe();
    }
}

pub fn open() {
    {
        let mut svc = DisplayConfigService::write();
        svc.selected = 0;
        svc.hover_index = None;
        svc.status_message = None;
    }
    crate::ui::modal_manager::ModalManager::open_exclusive(
        crate::ui::modal_manager::ModalType::DisplayConfig,
    );
    spawn_drm_wake_probe();
}

pub fn close() {
    {
        let mut svc = DisplayConfigService::write();
        svc.hover_index = None;
        svc.status_message = None;
    }
    crate::ui::modal_manager::ModalManager::close(
        crate::ui::modal_manager::ModalType::DisplayConfig,
    );
}

fn collect_outputs() -> (String, Vec<String>, i32) {
    let mut internal = "eDP-1".to_string();
    let mut externals: Vec<String> = Vec::new();
    let mut internal_width = 1920;

    if let Ok(outputs) = NiriService::query_outputs() {
        let mut keys: Vec<String> = outputs.keys().cloned().collect();
        keys.sort();
        for key in keys {
            if key.starts_with("eDP") {
                internal = key.clone();
                if let Some(logical) = outputs.get(&key).and_then(|o| o.logical.as_ref())
                    && logical.width > 0
                {
                    internal_width = logical.width as i32;
                }
            } else if !key.starts_with("Writeback") {
                externals.push(key);
            }
        }
    }

    // Fallback: include DRM-connected external ports even if Niri has not mapped them yet.
    if externals.is_empty()
        && let Ok(entries) = std::fs::read_dir("/sys/class/drm")
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(content) = std::fs::read_to_string(path.join("status"))
                && content.trim() == "connected"
                && let Some(name) = path.file_name().and_then(|n| n.to_str())
            {
                let port = name.split_once('-').map(|(_, p)| p).unwrap_or(name);
                if !port.starts_with("eDP")
                    && !port.starts_with("Writeback")
                    && !externals.iter().any(|existing| existing == port)
                {
                    externals.push(port.to_string());
                }
            }
        }
        externals.sort();
    }

    (internal, externals, internal_width)
}

pub fn plan_preset_actions(
    preset_id: &str,
    internal: &str,
    externals: &[String],
    internal_logical_width: i32,
) -> Result<Vec<(String, OutputAction)>, &'static str> {
    let pos = |x: i32, y: i32| OutputAction::Position {
        position: PositionToSet::Specific(ConfiguredPosition { x, y }),
    };

    match preset_id {
        "144hz" => Ok(vec![
            (internal.to_string(), OutputAction::On),
            (
                internal.to_string(),
                OutputAction::Mode {
                    mode: ModeToSet::Specific(ConfiguredMode {
                        width: 1920,
                        height: 1080,
                        refresh: Some(144.003),
                    }),
                },
            ),
        ]),
        "60hz" => Ok(vec![
            (internal.to_string(), OutputAction::On),
            (
                internal.to_string(),
                OutputAction::Mode {
                    mode: ModeToSet::Specific(ConfiguredMode {
                        width: 1920,
                        height: 1080,
                        refresh: Some(60.001),
                    }),
                },
            ),
        ]),
        "extend-right" => {
            if externals.is_empty() {
                return Err("No external display connected");
            }
            let mut actions = vec![
                (internal.to_string(), OutputAction::On),
                (internal.to_string(), pos(0, 0)),
            ];
            for (idx, ext) in externals.iter().enumerate() {
                actions.push((ext.clone(), OutputAction::On));
                actions.push((
                    ext.clone(),
                    if idx == 0 {
                        pos(internal_logical_width.max(1), 0)
                    } else {
                        OutputAction::Position {
                            position: PositionToSet::Automatic,
                        }
                    },
                ));
            }
            Ok(actions)
        }
        "mirror" => {
            let Some(ext) = externals.first() else {
                return Err("No external display connected");
            };
            Ok(vec![
                (internal.to_string(), OutputAction::On),
                (internal.to_string(), pos(0, 0)),
                (ext.clone(), OutputAction::On),
                (ext.clone(), pos(0, 0)),
            ])
        }
        "laptop-only" => {
            // Enable internal panel before powering down externals so Niri always keeps an active head.
            let mut actions = vec![(internal.to_string(), OutputAction::On)];
            for ext in externals {
                actions.push((ext.clone(), OutputAction::Off));
            }
            Ok(actions)
        }
        "clamshell" => {
            let Some(primary_ext) = externals.first() else {
                return Err("No external display connected");
            };
            // Enable external output before turning off internal panel.
            let mut actions = vec![
                (primary_ext.clone(), OutputAction::On),
                (primary_ext.clone(), pos(0, 0)),
            ];
            for ext in externals.iter().skip(1) {
                actions.push((ext.clone(), OutputAction::On));
                actions.push((
                    ext.clone(),
                    OutputAction::Position {
                        position: PositionToSet::Automatic,
                    },
                ));
            }
            actions.push((internal.to_string(), OutputAction::Off));
            Ok(actions)
        }
        "auto" => {
            let mut actions = Vec::new();
            for output in std::iter::once(internal).chain(externals.iter().map(String::as_str)) {
                actions.push((output.to_string(), OutputAction::On));
                actions.push((
                    output.to_string(),
                    OutputAction::Mode {
                        mode: ModeToSet::Automatic,
                    },
                ));
                actions.push((
                    output.to_string(),
                    OutputAction::Position {
                        position: PositionToSet::Automatic,
                    },
                ));
            }
            Ok(actions)
        }
        _ => Err("Unknown display preset"),
    }
}

fn send_display_notification(message: &str, urgency: amane::Urgency) {
    if amane::Notifications::read().running() {
        amane::Notifications::notify("dotfield", "Display Configurator", message, urgency);
    } else {
        let urgency_arg = match urgency {
            amane::Urgency::Critical => "critical",
            amane::Urgency::Low => "low",
            amane::Urgency::Normal => "normal",
        };
        let _ = Command::new("notify-send")
            .args([
                "-a",
                "dotfield",
                "-u",
                urgency_arg,
                "Display Configurator",
                message,
            ])
            .spawn();
    }
}

pub fn apply_preset(index: usize) {
    let Some(preset) = PRESETS.get(index) else {
        return;
    };

    let (mut internal, mut externals, mut internal_width) = collect_outputs();
    let actions = match plan_preset_actions(preset.id, &internal, &externals, internal_width) {
        Ok(actions) => actions,
        Err(reason) => {
            if reason == "No external display connected"
                && (probe_suspended_drm_and_wait() || DRM_WAKE_IN_FLIGHT.load(Ordering::Acquire))
            {
                if DRM_WAKE_IN_FLIGHT.load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(350));
                }
                (internal, externals, internal_width) = collect_outputs();
                match plan_preset_actions(preset.id, &internal, &externals, internal_width) {
                    Ok(actions) => actions,
                    Err(retry_reason) => {
                        DisplayConfigService::write().status_message =
                            Some(retry_reason.to_string());
                        send_display_notification(retry_reason, amane::Urgency::Normal);
                        return;
                    }
                }
            } else {
                DisplayConfigService::write().status_message = Some(reason.to_string());
                send_display_notification(reason, amane::Urgency::Normal);
                return;
            }
        }
    };

    for (output, action) in actions {
        if let Err(err) = NiriService::configure_output(output.clone(), action) {
            let msg = format!("Failed configuring {output}: {err}");
            DisplayConfigService::write().status_message = Some(msg.clone());
            send_display_notification(&msg, amane::Urgency::Critical);
            return;
        }
    }

    // Trigger wallpaper refresh for newly configured active displays
    let home = std::env::var("HOME").unwrap_or_default();
    let wp_script = format!("{home}/.config/dotfield/scripts/wallpaper.sh");
    if std::path::Path::new(&wp_script).exists() {
        let _ = Command::new("systemd-run")
            .args([
                "--user",
                "--scope",
                "--quiet",
                "sh",
                "-c",
                "sleep 0.3; exec \"$1\"",
                "_",
                &wp_script,
            ])
            .spawn();
    }

    send_display_notification(
        &format!("Applied preset: {}", preset.title),
        amane::Urgency::Normal,
    );
    close();
}

pub fn display_config_overlay() -> LayerWindow {
    let motion =
        crate::ui::modal_manager::modal_motion(crate::ui::modal_manager::ModalType::DisplayConfig);
    if !motion.visible {
        return LayerWindow::new()
            .width(1.0)
            .height(1.0)
            .target_output(OutputTarget::Active)
            .layer(Layer::Overlay)
            .visible(false)
            .namespace("dotfield-shell-display-config")
            .child(Rectangle::new().width(Parent).height(Parent));
    }

    let manifest = ConfigService::read().manifest.clone();
    let svc = DisplayConfigService::read();
    let selected_idx = svc.selected;
    let hover_idx = svc.hover_index;

    let tokens = ThemeTokens::from_manifest(&manifest);

    // Preset options
    let total_presets = PRESETS.len();
    let mut preset_rows: Vec<Box<dyn Widget>> = Vec::new();

    for (idx, preset) in PRESETS.iter().enumerate() {
        let is_selected = idx == selected_idx;
        let is_hovered = hover_idx == Some(idx);
        let badge_text = if is_selected { Some("Active") } else { None };

        let icon_box = Box::new(
            Rectangle::new()
                .width(30.0)
                .height(30.0)
                .radius(radius::SM)
                .fill(if is_selected {
                    tokens.surface_active
                } else {
                    tokens.surface_elevated
                })
                .border(1.0, tokens.border_subtle)
                .align_child(Align::Center, Align::Center)
                .child(
                    Text::new(preset.icon)
                        .size(15.0)
                        .color(if is_selected || is_hovered {
                            tokens.accent
                        } else {
                            tokens.text_secondary
                        })
                        .font(&tokens.font_mono)
                        .tight(),
                ),
        );

        let card = crate::ui::components::action_card_interactive(
            440.0,
            48.0,
            icon_box,
            preset.title,
            Some(preset.subtitle),
            badge_text,
            is_selected,
            is_hovered,
            move |inside| {
                let mut s = DisplayConfigService::write();
                if inside {
                    s.hover_index = Some(idx);
                } else if s.hover_index == Some(idx) {
                    s.hover_index = None;
                }
            },
            move || {
                apply_preset(idx);
            },
            &tokens,
        );

        preset_rows.push(Box::new(card));
    }

    let preset_list = Column::new(preset_rows).width(Parent).gap(spacing::GAP_SM);
    let subtitle = svc
        .status_message
        .as_deref()
        .unwrap_or("Niri Native Outputs");

    let dialog = crate::ui::components::modal_shell(
        480.0,
        520.0,
        "󰍹",
        "Display Profiles",
        Some(subtitle),
        Box::new(preset_list),
        vec![("↑↓", "Navigate"), ("Enter", "Apply"), ("Esc", "Cancel")],
        close,
        &tokens,
    );

    let dialog = motion.apply_centered_modal(dialog);

    LayerWindow::new()
        .width(480.0)
        .height(520.0)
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
        .keyboard(
            if crate::ui::modal_manager::ModalManager::is_open(
                crate::ui::modal_manager::ModalType::DisplayConfig,
            ) {
                Keyboard::Exclusive
            } else {
                Keyboard::None
            },
        )
        .on_key(move |key| {
            handle_key(key, total_presets);
        })
        .space(Zone::Ignore)
        .visible(motion.visible)
        .namespace("dotfield-shell-display-config")
        .child(dialog)
}

fn handle_key(key: Key, count: usize) {
    match key {
        Key::Down | Key::Character('j') => {
            let mut svc = DisplayConfigService::write();
            if count > 0 && svc.selected + 1 < count {
                svc.selected += 1;
            }
        }
        Key::Up | Key::Character('k') => {
            let mut svc = DisplayConfigService::write();
            svc.selected = svc.selected.saturating_sub(1);
        }
        Key::Escape => {
            close();
        }
        Key::Enter => {
            let svc = DisplayConfigService::read();
            let sel = svc.selected;
            drop(svc);
            apply_preset(sel);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_display_presets_present() {
        assert_eq!(PRESETS.len(), 7);
        assert_eq!(PRESETS[0].id, "144hz");
        assert_eq!(PRESETS[1].id, "60hz");
        assert_eq!(PRESETS[6].id, "auto");
        assert!(PRESETS.iter().all(|p| p.id != "kanshi"));
    }

    #[test]
    fn test_plan_extend_right_requires_external_display() {
        let res = plan_preset_actions("extend-right", "eDP-1", &[], 1920);
        assert!(res.is_err());
    }

    #[test]
    fn test_plan_extend_right_supports_arbitrary_connector_and_width() {
        let externals = vec!["DP-2".to_string()];
        let actions = plan_preset_actions("extend-right", "eDP-1", &externals, 1600).unwrap();

        assert!(
            actions
                .iter()
                .any(|(o, a)| o == "eDP-1" && matches!(a, OutputAction::On))
        );
        assert!(actions.iter().any(|(o, a)| {
            o == "eDP-1"
                && matches!(
                    a,
                    OutputAction::Position {
                        position: PositionToSet::Specific(ConfiguredPosition { x: 0, y: 0 }),
                    }
                )
        }));
        assert!(
            actions
                .iter()
                .any(|(o, a)| o == "DP-2" && matches!(a, OutputAction::On))
        );
        assert!(actions.iter().any(|(o, a)| {
            o == "DP-2"
                && matches!(
                    a,
                    OutputAction::Position {
                        position: PositionToSet::Specific(ConfiguredPosition { x: 1600, y: 0 }),
                    }
                )
        }));
    }

    #[test]
    fn test_plan_clamshell_enables_external_before_disabling_internal() {
        let externals = vec!["DP-2".to_string()];
        let actions = plan_preset_actions("clamshell", "eDP-1", &externals, 1920).unwrap();

        let ext_on_pos = actions
            .iter()
            .position(|(o, a)| o == "DP-2" && matches!(a, OutputAction::On))
            .expect("external output must be turned On");
        let int_off_pos = actions
            .iter()
            .position(|(o, a)| o == "eDP-1" && matches!(a, OutputAction::Off))
            .expect("internal output must be turned Off");

        assert!(ext_on_pos < int_off_pos);
    }

    #[test]
    fn test_plan_laptop_only_enables_internal_before_disabling_externals() {
        let externals = vec!["HDMI-A-1".to_string(), "DP-2".to_string()];
        let actions = plan_preset_actions("laptop-only", "eDP-1", &externals, 1920).unwrap();

        let int_on_pos = actions
            .iter()
            .position(|(o, a)| o == "eDP-1" && matches!(a, OutputAction::On))
            .expect("internal output must be turned On");
        let hdmi_off_pos = actions
            .iter()
            .position(|(o, a)| o == "HDMI-A-1" && matches!(a, OutputAction::Off))
            .expect("HDMI-A-1 must be turned Off");
        let dp_off_pos = actions
            .iter()
            .position(|(o, a)| o == "DP-2" && matches!(a, OutputAction::Off))
            .expect("DP-2 must be turned Off");

        assert!(int_on_pos < hdmi_off_pos);
        assert!(int_on_pos < dp_off_pos);
    }

    #[test]
    fn test_plan_auto_enables_all_outputs_with_automatic_mode_and_position() {
        let externals = vec!["DP-2".to_string()];
        let actions = plan_preset_actions("auto", "eDP-1", &externals, 1920).unwrap();

        for output in ["eDP-1", "DP-2"] {
            assert!(
                actions
                    .iter()
                    .any(|(o, a)| o == output && matches!(a, OutputAction::On))
            );
            assert!(actions.iter().any(|(o, a)| {
                o == output
                    && matches!(
                        a,
                        OutputAction::Mode {
                            mode: ModeToSet::Automatic,
                        }
                    )
            }));
            assert!(actions.iter().any(|(o, a)| {
                o == output
                    && matches!(
                        a,
                        OutputAction::Position {
                            position: PositionToSet::Automatic,
                        }
                    )
            }));
        }
    }

    #[test]
    fn test_display_service_default() {
        let svc = DisplayConfigService::new();
        assert_eq!(svc.selected, 0);
    }

    #[test]
    fn test_display_toggle_and_close() {
        let _lock = crate::ui::TEST_UI_MUTEX.lock().unwrap();
        close();
        assert!(!crate::ui::modal_manager::ModalManager::is_open(
            crate::ui::modal_manager::ModalType::DisplayConfig
        ));

        toggle();
        assert!(crate::ui::modal_manager::ModalManager::is_open(
            crate::ui::modal_manager::ModalType::DisplayConfig
        ));

        close();
        assert!(!crate::ui::modal_manager::ModalManager::is_open(
            crate::ui::modal_manager::ModalType::DisplayConfig
        ));
    }

    #[test]
    fn test_find_suspended_drm_nodes_filters_active_and_connectors() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("amane_drm_test_{nanos}"));
        let drm_class = root.join("sys/class/drm");
        let dev_dri = root.join("dev/dri");

        std::fs::create_dir_all(drm_class.join("card1/device/power")).unwrap();
        std::fs::create_dir_all(drm_class.join("card1/device/drm/renderD129")).unwrap();
        std::fs::write(
            drm_class.join("card1/device/power/runtime_status"),
            "suspended\n",
        )
        .unwrap();

        std::fs::create_dir_all(drm_class.join("card2/device/power")).unwrap();
        std::fs::write(
            drm_class.join("card2/device/power/runtime_status"),
            "active\n",
        )
        .unwrap();

        // Connector entries (e.g. card1-HDMI-A-1) must be ignored even if their device is suspended.
        std::fs::create_dir_all(drm_class.join("card1-HDMI-A-1/device/power")).unwrap();
        std::fs::write(
            drm_class.join("card1-HDMI-A-1/device/power/runtime_status"),
            "suspended\n",
        )
        .unwrap();

        let groups = find_suspended_drm_nodes(&drm_class, &dev_dri);
        assert_eq!(groups.len(), 1);
        assert_eq!(
            groups[0],
            vec![dev_dri.join("card1"), dev_dri.join("renderD129")]
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
