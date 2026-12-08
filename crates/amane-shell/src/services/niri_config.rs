//! Niri Compositor Configuration Generator & Validator Service.
//! Safely persists user preferences to `compositor/niri/conf.d/99-amane-settings.kdl`
//! and validates with `niri validate` before reloading or reverting on failure.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use amane::Service;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NiriShortcutBind {
    pub id: String,
    pub file_name: String,
    pub category: String,
    pub key: String,
    pub props: String,
    pub action: String,
    pub description: String,
    pub line_idx: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NiriSettingsState {
    // Workspaces
    pub gaps: f32,
    pub default_column_width: f32, // proportion (0.33, 0.5, 0.66, 1.0)
    pub center_focused_column: String, // "never", "always", "on-overflow"

    // Animations
    pub animations_enabled: bool,
    pub animation_duration_ms: u32,
    pub animation_curve: String, // "ease-out-cubic", "linear", "ease-out-quad"

    // Window Rules
    pub border_width: f32,
    pub active_border_color: String,
    pub inactive_border_color: String,
    pub corner_radius: f32,
    pub active_window_opacity: f32,

    // Input & Peripherals
    pub natural_scroll: bool,
    pub tap_to_click: bool,
    pub dwt: bool, // disable-while-typing
    pub repeat_delay: u32,
    pub repeat_rate: u32,
    pub mouse_accel_speed: f64, // -1.0 to 1.0

    // Compositor Keybindings
    pub shortcuts: Vec<NiriShortcutBind>,

    // Status
    pub last_status: Option<String>,
}

impl Default for NiriSettingsState {
    fn default() -> Self {
        Self {
            gaps: 8.0,
            default_column_width: 0.5,
            center_focused_column: "never".to_string(),
            animations_enabled: true,
            animation_duration_ms: 110,
            animation_curve: "ease-out-cubic".to_string(),
            border_width: 2.0,
            active_border_color: "#04C5F0".to_string(),
            inactive_border_color: "#251B4A".to_string(),
            corner_radius: 8.0,
            active_window_opacity: 0.82,
            natural_scroll: true,
            tap_to_click: true,
            dwt: true,
            repeat_delay: 200,
            repeat_rate: 50,
            mouse_accel_speed: 0.0,
            shortcuts: Vec::new(),
            last_status: None,
        }
    }
}

pub struct NiriConfigService {
    pub state: NiriSettingsState,
}

impl Service for NiriConfigService {
    fn new() -> Self {
        let mut svc = Self {
            state: NiriSettingsState::default(),
        };
        svc.load_from_kdl();
        svc
    }

    fn initial() -> Option<Self> {
        Some(Self {
            state: NiriSettingsState::default(),
        })
    }

    fn hydrate() {
        let loaded = Self::new();
        Self::write().state = loaded.state;
        amane::request_frame();
    }

    fn interval() -> Duration {
        Duration::from_secs(60)
    }

    fn update(&mut self) -> bool {
        false
    }
}

impl NiriConfigService {
    fn conf_d_dir() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let dotfield_dir =
            PathBuf::from(&home).join("dev/projects/dotfield/compositor/niri/conf.d");
        if dotfield_dir.exists() {
            return dotfield_dir;
        }
        PathBuf::from(&home).join(".config/niri/conf.d")
    }

    fn conf_d_path() -> PathBuf {
        Self::conf_d_dir().join("99-amane-settings.kdl")
    }

    fn master_config_path() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let dotfield_master =
            PathBuf::from(&home).join("dev/projects/dotfield/compositor/niri/config.kdl");
        if dotfield_master.exists() {
            return dotfield_master;
        }
        PathBuf::from(&home).join(".config/niri/config.kdl")
    }

    pub fn load_from_kdl(&mut self) {
        let path = Self::conf_d_path();
        if path.exists()
            && let Ok(content) = fs::read_to_string(&path)
        {
            self.parse_kdl_content(&content);
        }
        self.state.shortcuts = parse_shortcuts_from_dir(&Self::conf_d_dir());
    }

    pub fn refresh_shortcuts() {
        let parsed = parse_shortcuts_from_dir(&Self::conf_d_dir());
        let mut svc = NiriConfigService::write();
        if svc.state.shortcuts != parsed {
            svc.state.shortcuts = parsed;
            amane::request_frame();
        }
    }

    pub fn update_shortcut_key(id: &str, new_key_raw: &str) -> Result<String, String> {
        let msg = update_shortcut_key_in_dir(
            &Self::conf_d_dir(),
            &Self::master_config_path(),
            id,
            new_key_raw,
            true,
        )?;
        let refreshed = parse_shortcuts_from_dir(&Self::conf_d_dir());
        {
            let mut svc = NiriConfigService::write();
            svc.state.shortcuts = refreshed;
            svc.state.last_status = Some(msg.clone());
        }
        amane::request_frame();
        Ok(msg)
    }

    pub fn parse_kdl_content(&mut self, content: &str) {
        for line in content.lines() {
            let trimmed = line.trim();
            if let Some(val) = trimmed.strip_prefix("gaps ") {
                if let Ok(g) = val.parse::<f32>() {
                    self.state.gaps = g;
                }
            } else if let Some(val) = trimmed
                .strip_prefix("default-column-width { proportion ")
                .and_then(|s| s.strip_suffix("; }"))
            {
                if let Ok(p) = val.parse::<f32>() {
                    self.state.default_column_width = p;
                }
            } else if let Some(val) = trimmed.strip_prefix("geometry-corner-radius ") {
                if let Ok(r) = val.parse::<f32>() {
                    self.state.corner_radius = r;
                }
            } else if let Some(val) = trimmed.strip_prefix("repeat-delay ") {
                if let Ok(d) = val.parse::<u32>() {
                    self.state.repeat_delay = d;
                }
            } else if let Some(val) = trimmed.strip_prefix("repeat-rate ") {
                if let Ok(r) = val.parse::<u32>() {
                    self.state.repeat_rate = r;
                }
            } else if let Some(val) = trimmed.strip_prefix("active-color ") {
                let cleaned = val.trim_matches('"');
                self.state.active_border_color = cleaned.to_string();
            }
        }
    }

    pub fn generate_kdl(state: &NiriSettingsState) -> String {
        let mut out = String::new();
        out.push_str("// Dotfield Amane Generated Dynamic Compositor Configuration\n");
        out.push_str("// Auto-generated by amane-settings UI with rollback safety\n\n");

        // Layout & Workspaces
        out.push_str("layout {\n");
        out.push_str(&format!("    gaps {}\n", state.gaps));
        out.push_str(&format!(
            "    center-focused-column \"{}\"\n",
            state.center_focused_column
        ));
        out.push_str(&format!(
            "    default-column-width {{ proportion {}; }}\n",
            state.default_column_width
        ));
        out.push_str("    border {\n");
        out.push_str(&format!("        width {}\n", state.border_width));
        out.push_str(&format!(
            "        active-color \"{}\"\n",
            state.active_border_color
        ));
        out.push_str(&format!(
            "        inactive-color \"{}\"\n",
            state.inactive_border_color
        ));
        out.push_str("    }\n");
        out.push_str("}\n\n");

        // Window Rules (Geometry Corner Radius & Opacity)
        out.push_str("window-rule {\n");
        out.push_str(&format!(
            "    geometry-corner-radius {}\n",
            state.corner_radius
        ));
        out.push_str("    clip-to-geometry true\n");
        out.push_str("}\n\n");

        // Animations
        if state.animations_enabled {
            out.push_str("animations {\n");
            out.push_str("    workspace-switch {\n");
            out.push_str(&format!(
                "        duration-ms {}\n",
                state.animation_duration_ms
            ));
            out.push_str(&format!("        curve \"{}\"\n", state.animation_curve));
            out.push_str("    }\n");
            out.push_str("    horizontal-view-movement {\n");
            out.push_str(&format!(
                "        duration-ms {}\n",
                state.animation_duration_ms
            ));
            out.push_str(&format!("        curve \"{}\"\n", state.animation_curve));
            out.push_str("    }\n");
            out.push_str("    window-open {\n");
            out.push_str(&format!(
                "        duration-ms {}\n",
                state.animation_duration_ms
            ));
            out.push_str(&format!("        curve \"{}\"\n", state.animation_curve));
            out.push_str("    }\n");
            out.push_str("    window-close {\n");
            out.push_str(&format!(
                "        duration-ms {}\n",
                (state.animation_duration_ms as f32 * 0.9) as u32
            ));
            out.push_str(&format!("        curve \"{}\"\n", state.animation_curve));
            out.push_str("    }\n");
            out.push_str("}\n\n");
        } else {
            out.push_str("animations {\n");
            out.push_str("    off\n");
            out.push_str("}\n\n");
        }

        // Input & Touchpad
        out.push_str("input {\n");
        out.push_str("    keyboard {\n");
        out.push_str(&format!("        repeat-delay {}\n", state.repeat_delay));
        out.push_str(&format!("        repeat-rate {}\n", state.repeat_rate));
        out.push_str("    }\n");
        out.push_str("    touchpad {\n");
        if state.tap_to_click {
            out.push_str("        tap\n");
        }
        if state.natural_scroll {
            out.push_str("        natural-scroll\n");
        }
        if state.dwt {
            out.push_str("        dwt\n");
        }
        out.push_str("    }\n");
        out.push_str("}\n");

        out
    }

    pub fn update_and_validate<F>(mutate: F) -> Result<(), String>
    where
        F: FnOnce(&mut NiriSettingsState),
    {
        Self::apply_and_validate(mutate)
    }

    pub fn apply_and_validate<F>(mutate: F) -> Result<(), String>
    where
        F: FnOnce(&mut NiriSettingsState),
    {
        let target_path = Self::conf_d_path();
        let backup_path = target_path.with_extension("kdl.bak");
        let master_path = Self::master_config_path();

        let old_state = {
            let svc = NiriConfigService::read();
            svc.state.clone()
        };

        let mut new_state = old_state.clone();
        mutate(&mut new_state);

        // Ensure parent dir exists
        if let Some(parent) = target_path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        // Create backup of current 99-amane-settings.kdl if it exists
        if target_path.exists() {
            let _ = fs::copy(&target_path, &backup_path);
        }

        let rendered = Self::generate_kdl(&new_state);
        if let Err(e) = fs::write(&target_path, &rendered) {
            return Err(format!("Failed to write dynamic config: {e}"));
        }

        // Validate using `niri validate -c <master_path>`
        let validate_status = Command::new("niri")
            .args(["validate", "-c", &master_path.to_string_lossy()])
            .output();

        match validate_status {
            Ok(output) if output.status.success() => {
                // Success! Update in-memory state
                {
                    let mut svc = NiriConfigService::write();
                    svc.state = new_state;
                    svc.state.last_status = Some("Niri config validated and applied".to_string());
                }
                // Reload live Niri session via IPC
                let _ = Command::new("niri")
                    .args(["msg", "action", "load-config-file"])
                    .status();

                // Clean backup
                if backup_path.exists() {
                    let _ = fs::remove_file(&backup_path);
                }
                amane::request_frame();
                Ok(())
            }
            Ok(output) => {
                // Validation failed! Rollback immediately
                let err_msg = String::from_utf8_lossy(&output.stderr).to_string();
                if backup_path.exists() {
                    let _ = fs::copy(&backup_path, &target_path);
                    let _ = fs::remove_file(&backup_path);
                } else if target_path.exists() {
                    let _ = fs::remove_file(&target_path);
                }
                {
                    let mut svc = NiriConfigService::write();
                    svc.state = old_state;
                    svc.state.last_status =
                        Some(format!("Validation failed, rolled back: {err_msg}"));
                }
                Err(format!("Validation failed: {err_msg}"))
            }
            Err(_e) => {
                // niri binary not runnable or not in PATH
                // In non-niri environments (or headless tests), accept valid KDL
                {
                    let mut svc = NiriConfigService::write();
                    svc.state = new_state;
                    svc.state.last_status =
                        Some("Applied without active niri validation".to_string());
                }
                if backup_path.exists() {
                    let _ = fs::remove_file(&backup_path);
                }
                amane::request_frame();
                Ok(())
            }
        }
    }
}

const SHORTCUT_BIND_FILES: &[&str] = &["08-binds.kdl", "06-window-tiling.kdl", "07-floating.kdl"];

pub fn parse_shortcuts_from_dir(conf_d_dir: &Path) -> Vec<NiriShortcutBind> {
    let mut all = Vec::new();
    for file_name in SHORTCUT_BIND_FILES {
        let path = conf_d_dir.join(file_name);
        if let Ok(content) = fs::read_to_string(&path) {
            all.extend(parse_binds_kdl(file_name, &content));
        }
    }
    all
}

pub fn parse_binds_kdl(file_name: &str, content: &str) -> Vec<NiriShortcutBind> {
    let mut binds = Vec::new();
    let mut in_binds = false;
    let mut depth: i32 = 0;

    for (line_idx, raw_line) in content.lines().enumerate() {
        let (code, comment) = split_unquoted_comment(raw_line);
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }

        if !in_binds {
            if trimmed.starts_with("binds") && trimmed.contains('{') {
                in_binds = true;
                depth = brace_delta(trimmed);
            }
            continue;
        }

        if depth == 1
            && let Some(open_idx) = find_unquoted_char(trimmed, '{')
            && let Some(close_idx) = rfind_unquoted_char(trimmed, '}')
            && close_idx > open_idx
        {
            let lhs = trimmed[..open_idx].trim();
            let action = trimmed[open_idx + 1..close_idx].trim().to_string();
            let mut parts = lhs.split_whitespace();
            if let Some(key) = parts.next() {
                let props = parts.collect::<Vec<_>>().join(" ");
                let description = derive_shortcut_description(comment, &action);
                let category = classify_shortcut(file_name, &action);
                binds.push(NiriShortcutBind {
                    id: format!("{file_name}:{line_idx}"),
                    file_name: file_name.to_string(),
                    category,
                    key: key.to_string(),
                    props,
                    action,
                    description,
                    line_idx,
                });
            }
        }

        depth += brace_delta(trimmed);
        if depth <= 0 {
            in_binds = false;
            depth = 0;
        }
    }

    binds
}

fn split_unquoted_comment(line: &str) -> (&str, Option<&str>) {
    let bytes = line.as_bytes();
    let mut in_quotes = false;
    let mut escape = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if escape {
            escape = false;
            i += 1;
            continue;
        }
        if b == b'\\' && in_quotes {
            escape = true;
            i += 1;
            continue;
        }
        if b == b'"' {
            in_quotes = !in_quotes;
        } else if !in_quotes && b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            return (&line[..i], Some(line[i + 2..].trim()));
        }
        i += 1;
    }
    (line, None)
}

fn find_unquoted_char(s: &str, target: char) -> Option<usize> {
    let mut in_quotes = false;
    let mut escape = false;
    for (idx, ch) in s.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if ch == '\\' && in_quotes {
            escape = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if !in_quotes && ch == target {
            return Some(idx);
        }
    }
    None
}

fn rfind_unquoted_char(s: &str, target: char) -> Option<usize> {
    let mut in_quotes = false;
    let mut escape = false;
    let mut last = None;
    for (idx, ch) in s.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if ch == '\\' && in_quotes {
            escape = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if !in_quotes && ch == target {
            last = Some(idx);
        }
    }
    last
}

fn brace_delta(s: &str) -> i32 {
    let mut in_quotes = false;
    let mut escape = false;
    let mut delta = 0;
    for ch in s.chars() {
        if escape {
            escape = false;
            continue;
        }
        if ch == '\\' && in_quotes {
            escape = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if !in_quotes {
            if ch == '{' {
                delta += 1;
            } else if ch == '}' {
                delta -= 1;
            }
        }
    }
    delta
}

fn strip_key_hint_prefix(comment: &str) -> &str {
    if let Some((prefix, rest)) = comment.split_once(':') {
        let p = prefix.trim();
        let has_mod = p.contains('+')
            || matches!(
                p,
                "Print" | "Super" | "Super_L" | "Super_R" | "XF86" | "Escape"
            );
        if has_mod && p.len() <= 28 && !rest.trim().is_empty() {
            return rest.trim();
        }
    }
    comment.trim()
}

fn derive_shortcut_description(comment: Option<&str>, action: &str) -> String {
    if let Some(c) = comment {
        let cleaned = strip_key_hint_prefix(c);
        if !cleaned.is_empty() {
            return cleaned.to_string();
        }
    }
    humanize_niri_action(action)
}

fn humanize_niri_action(action: &str) -> String {
    let clean = action.trim().trim_end_matches(';').trim();
    if let Some(rest) = clean.strip_prefix("spawn ") {
        if rest.contains("osd.sh\"") {
            if let Some(arg) = rest.split_whitespace().last() {
                return format!("OSD: {}", arg.trim_matches('"').replace('_', " "));
            }
        } else if rest.contains("amane-msg")
            && let Some(arg) = rest.split_whitespace().last()
        {
            let target = arg.trim_matches('"').replace('-', " ");
            return format!("Open {}", title_case_words(&target));
        }
        return format!("Run {}", rest.replace('"', ""));
    }
    let parts: Vec<&str> = clean.split_whitespace().collect();
    if let Some((cmd, args)) = parts.split_first() {
        let label = title_case_words(&cmd.replace('-', " "));
        if args.is_empty() {
            return label;
        }
        let arg_str = args.join(" ").replace('"', "");
        return format!("{label} ({arg_str})");
    }
    clean.to_string()
}

fn title_case_words(input: &str) -> String {
    input
        .split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn classify_shortcut(file_name: &str, action: &str) -> String {
    if action.contains("workspace") {
        return "Workspaces".to_string();
    }
    if action.contains("screenshot.sh")
        || action.contains("osd.sh")
        || action.contains("lock.sh")
        || action.contains("powermenu")
        || action.contains("btop")
        || action.contains("XF86")
    {
        return "System & Media".to_string();
    }
    if file_name == "06-window-tiling.kdl"
        || file_name == "07-floating.kdl"
        || action.contains("window")
        || action.contains("column")
    {
        return "Windows & Tiling".to_string();
    }
    "Shell & Apps".to_string()
}

pub fn validate_shortcut_key_token(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Shortcut key cannot be empty".to_string());
    }
    if trimmed
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '{' | '}' | '"' | '\'' | ';'))
    {
        return Err("Shortcut cannot contain spaces, quotes, braces, or ';'".to_string());
    }
    if trimmed.starts_with('+') || trimmed.ends_with('+') || trimmed.contains("++") {
        return Err("Invalid '+' placement in shortcut key".to_string());
    }
    Ok(trimmed.to_string())
}

pub fn has_shortcut_modifier(combo: &str, modifier: &str) -> bool {
    combo
        .split('+')
        .any(|part| part.trim().eq_ignore_ascii_case(modifier))
}

pub fn toggle_shortcut_modifier(combo: &str, modifier: &str) -> String {
    const MOD_ORDER: &[&str] = &["Ctrl", "Mod", "Super", "Alt", "Shift"];
    let parts: Vec<&str> = combo
        .split('+')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return modifier.to_string();
    }

    let mut active_mods: Vec<String> = Vec::new();
    let mut keys: Vec<String> = Vec::new();

    for p in parts {
        if let Some(&canonical) = MOD_ORDER.iter().find(|m| m.eq_ignore_ascii_case(p)) {
            if !active_mods
                .iter()
                .any(|m| m.eq_ignore_ascii_case(canonical))
            {
                active_mods.push(canonical.to_string());
            }
        } else {
            keys.push(p.to_string());
        }
    }

    if let Some(pos) = active_mods
        .iter()
        .position(|m| m.eq_ignore_ascii_case(modifier))
    {
        active_mods.remove(pos);
    } else if let Some(&canonical) = MOD_ORDER.iter().find(|m| m.eq_ignore_ascii_case(modifier)) {
        active_mods.push(canonical.to_string());
    }

    active_mods.sort_by_key(|m| {
        MOD_ORDER
            .iter()
            .position(|o| o.eq_ignore_ascii_case(m))
            .unwrap_or(99)
    });

    active_mods.extend(keys);
    active_mods.join("+")
}

pub fn rewrite_bind_key_line(line: &str, old_key: &str, new_key: &str) -> Result<String, String> {
    let valid_new = validate_shortcut_key_token(new_key)?;
    let indent_len = line.len() - line.trim_start().len();
    let trimmed = &line[indent_len..];
    if !trimmed.starts_with(old_key) {
        return Err(format!("Expected bind starting with '{old_key}'"));
    }
    let after = &trimmed[old_key.len()..];
    if !after.is_empty() && !after.starts_with(char::is_whitespace) && !after.starts_with('{') {
        return Err(format!("Bind key mismatch for '{old_key}'"));
    }
    Ok(format!("{}{}{}", &line[..indent_len], valid_new, after))
}

fn update_shortcut_key_in_dir(
    conf_d_dir: &Path,
    master_config: &Path,
    id: &str,
    new_key_raw: &str,
    run_niri: bool,
) -> Result<String, String> {
    let new_key = validate_shortcut_key_token(new_key_raw)?;
    let shortcuts = parse_shortcuts_from_dir(conf_d_dir);
    let target = shortcuts
        .iter()
        .find(|b| b.id == id)
        .ok_or_else(|| "Shortcut entry not found".to_string())?
        .clone();

    if target.key == new_key {
        return Ok(format!("Shortcut unchanged ({})", target.key));
    }

    if let Some(conflict) = shortcuts
        .iter()
        .find(|b| b.id != target.id && b.key.eq_ignore_ascii_case(&new_key))
    {
        return Err(format!(
            "'{}' is already bound to {}",
            conflict.key, conflict.description
        ));
    }

    let file_path = conf_d_dir.join(&target.file_name);
    let original_content =
        fs::read_to_string(&file_path).map_err(|e| format!("Failed to read file: {e}"))?;
    let had_trailing_nl = original_content.ends_with('\n');
    let mut lines: Vec<String> = original_content.lines().map(str::to_string).collect();
    let orig_line = lines
        .get(target.line_idx)
        .ok_or_else(|| "Shortcut line index out of range".to_string())?;
    lines[target.line_idx] = rewrite_bind_key_line(orig_line, &target.key, &new_key)?;

    let mut updated = lines.join("\n");
    if had_trailing_nl {
        updated.push('\n');
    }

    let backup_path = file_path.with_extension("kdl.bak");
    let _ = fs::copy(&file_path, &backup_path);
    if let Err(e) = fs::write(&file_path, &updated) {
        let _ = fs::remove_file(&backup_path);
        return Err(format!("Failed to write {}: {e}", target.file_name));
    }

    if run_niri {
        match Command::new("niri")
            .args(["validate", "-c", &master_config.to_string_lossy()])
            .output()
        {
            Ok(out) if out.status.success() => {
                let _ = Command::new("niri")
                    .args(["msg", "action", "load-config-file"])
                    .status();
            }
            Ok(out) => {
                let err_msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
                if backup_path.exists() {
                    let _ = fs::copy(&backup_path, &file_path);
                    let _ = fs::remove_file(&backup_path);
                }
                let short_err = err_msg.lines().next().unwrap_or("Invalid Niri keybind");
                return Err(format!("Invalid keybind '{new_key}': {short_err}"));
            }
            Err(_) => {}
        }
    }

    let _ = fs::remove_file(&backup_path);
    Ok(format!("Updated '{}' to {}", target.description, new_key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kdl_generation_and_defaults() {
        let state = NiriSettingsState::default();
        let rendered = NiriConfigService::generate_kdl(&state);
        assert!(rendered.contains("gaps 8"));
        assert!(rendered.contains("default-column-width { proportion 0.5; }"));
        assert!(rendered.contains("geometry-corner-radius 8"));
        assert!(rendered.contains("repeat-delay 200"));
        assert!(rendered.contains("natural-scroll"));
        assert!(rendered.contains("workspace-switch"));
    }

    #[test]
    fn test_kdl_parsing_values() {
        let content = r##"
            layout {
                gaps 16
                default-column-width { proportion 0.66667; }
                border {
                    active-color "#FF007F"
                }
            }
            window-rule {
                geometry-corner-radius 14
            }
            input {
                keyboard {
                    repeat-delay 180
                    repeat-rate 60
                }
            }
        "##;
        let mut svc = NiriConfigService {
            state: NiriSettingsState::default(),
        };
        svc.parse_kdl_content(content);
        assert_eq!(svc.state.gaps, 16.0);
        assert!((svc.state.default_column_width - 0.66667).abs() < 0.001);
        assert_eq!(svc.state.corner_radius, 14.0);
        assert_eq!(svc.state.repeat_delay, 180);
        assert_eq!(svc.state.repeat_rate, 60);
        assert_eq!(svc.state.active_border_color, "#FF007F");
    }

    #[test]
    fn test_animations_disabled_kdl() {
        let state = NiriSettingsState {
            animations_enabled: false,
            ..Default::default()
        };
        let rendered = NiriConfigService::generate_kdl(&state);
        assert!(rendered.contains("animations {\n    off\n}"));
    }

    #[test]
    fn test_parse_and_rewrite_niri_shortcuts() {
        let kdl = r#"// test binds
binds {
    Mod+E { spawn "sh" "-c" "files"; } // Win+E: Run-or-Raise File Explorer
    XF86AudioRaiseVolume allow-when-locked=true { spawn "osd" "up"; }
    Mod+F { maximize-window-to-edges; }
}
"#;
        let binds = parse_binds_kdl("08-binds.kdl", kdl);
        assert_eq!(binds.len(), 3);
        assert_eq!(binds[0].key, "Mod+E");
        assert_eq!(binds[0].description, "Run-or-Raise File Explorer");
        assert_eq!(binds[1].props, "allow-when-locked=true");
        assert_eq!(binds[2].description, "Maximize Window To Edges");

        let rewritten = rewrite_bind_key_line(
            "    XF86AudioRaiseVolume allow-when-locked=true { spawn \"osd\" \"up\"; } // vol",
            "XF86AudioRaiseVolume",
            "Mod+Up",
        )
        .unwrap();
        assert_eq!(
            rewritten,
            "    Mod+Up allow-when-locked=true { spawn \"osd\" \"up\"; } // vol"
        );
    }

    #[test]
    fn test_shortcut_update_conflict_and_modifier_toggle() {
        assert_eq!(toggle_shortcut_modifier("Mod+E", "Shift"), "Mod+Shift+E");
        assert_eq!(toggle_shortcut_modifier("Mod+Shift+E", "Shift"), "Mod+E");
        assert_eq!(toggle_shortcut_modifier("Print", "Mod"), "Mod+Print");

        let tmp = std::env::temp_dir().join(format!(
            "amane_shortcut_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&tmp).unwrap();
        fs::write(
            tmp.join("08-binds.kdl"),
            "binds {\n    Mod+E { spawn \"files\"; } // Win+E: Files\n    Mod+Q { close-window; }\n}\n",
        )
        .unwrap();

        let err = update_shortcut_key_in_dir(
            &tmp,
            &tmp.join("config.kdl"),
            "08-binds.kdl:1",
            "Mod+Q",
            false,
        )
        .unwrap_err();
        assert!(err.contains("already bound"));

        let bad = update_shortcut_key_in_dir(
            &tmp,
            &tmp.join("config.kdl"),
            "08-binds.kdl:1",
            "Mod E",
            false,
        )
        .unwrap_err();
        assert!(bad.contains("spaces"));

        let ok = update_shortcut_key_in_dir(
            &tmp,
            &tmp.join("config.kdl"),
            "08-binds.kdl:1",
            "Mod+O",
            false,
        )
        .unwrap();
        assert!(ok.contains("Mod+O"));
        let disk = fs::read_to_string(tmp.join("08-binds.kdl")).unwrap();
        assert!(disk.contains("    Mod+O { spawn \"files\"; } // Win+E: Files"));
        let _ = fs::remove_dir_all(&tmp);
    }
}
