use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use amane::Service;

use crate::config::{ConfigService, NightLightMode, ShellManifest};

static NIGHT_LIGHT_ACTIVE: AtomicBool = AtomicBool::new(false);
static NIGHT_LIGHT_TEMP: AtomicU32 = AtomicU32::new(4000);

pub struct NightLightService {
    pub enabled: bool,
    pub night_temp: u32,
    pub day_temp: u32,
    pub mode: NightLightMode,
}

impl Service for NightLightService {
    fn new() -> Self {
        let manifest = ConfigService::read().manifest.clone();
        let enabled = manifest.night_light.enabled;
        let night_temp = manifest.night_light.night_temp;
        let day_temp = manifest.night_light.day_temp;
        let mode = manifest.night_light.mode;

        NIGHT_LIGHT_ACTIVE.store(enabled, Ordering::Relaxed);
        NIGHT_LIGHT_TEMP.store(night_temp, Ordering::Relaxed);

        if enabled {
            spawn_wlsunset(&manifest);
        }

        Self {
            enabled,
            night_temp,
            day_temp,
            mode,
        }
    }

    fn interval() -> Duration {
        Duration::from_secs(60)
    }
}

impl NightLightService {
    pub fn is_active() -> bool {
        NIGHT_LIGHT_ACTIVE.load(Ordering::Relaxed)
    }

    pub fn current_temp() -> u32 {
        NIGHT_LIGHT_TEMP.load(Ordering::Relaxed)
    }

    pub fn sync_with_manifest() {
        let manifest = ConfigService::read().manifest.clone();
        let enabled = manifest.night_light.enabled;
        let temp = manifest.night_light.night_temp;

        NIGHT_LIGHT_ACTIVE.store(enabled, Ordering::Relaxed);
        NIGHT_LIGHT_TEMP.store(temp, Ordering::Relaxed);

        if enabled {
            kill_wlsunset();
            spawn_wlsunset(&manifest);
        } else {
            kill_wlsunset();
        }
    }

    pub fn toggle() {
        let _ = ConfigService::update_and_save(|m| {
            m.night_light.enabled = !m.night_light.enabled;
        });
        Self::sync_with_manifest();
        amane::request_frame();
    }

    pub fn set_temperature(temp: u32) {
        let clamped = temp.clamp(1000, 10000);
        let _ = ConfigService::update_and_save(|m| {
            m.night_light.night_temp = clamped;
        });
        Self::sync_with_manifest();
        amane::request_frame();
    }

    pub fn set_mode(mode: NightLightMode) {
        let _ = ConfigService::update_and_save(|m| {
            m.night_light.mode = mode;
        });
        Self::sync_with_manifest();
        amane::request_frame();
    }

    pub fn set_schedule(sunrise: &str, sunset: &str) -> Result<(), String> {
        let sr = sunrise.trim().to_string();
        let ss = sunset.trim().to_string();
        if !is_valid_hhmm(&sr) || !is_valid_hhmm(&ss) {
            return Err("Invalid time format — use HH:MM (00:00–23:59)".to_string());
        }
        let _ = ConfigService::update_and_save(|m| {
            m.night_light.sunrise = sr;
            m.night_light.sunset = ss;
            m.night_light.mode = NightLightMode::Schedule;
        });
        Self::sync_with_manifest();
        amane::request_frame();
        Ok(())
    }
}

pub fn is_valid_hhmm(s: &str) -> bool {
    let Some((h, m)) = s.split_once(':') else {
        return false;
    };
    if h.len() != 2 || m.len() != 2 {
        return false;
    }
    matches!((h.parse::<u8>(), m.parse::<u8>()), (Ok(hh), Ok(mm)) if hh < 24 && mm < 60)
}

pub fn build_wlsunset_args(manifest: &ShellManifest) -> Vec<String> {
    let night_temp = manifest.night_light.night_temp.to_string();
    let day_temp = manifest.night_light.day_temp.to_string();
    let mut args = Vec::new();

    if manifest.night_light.mode == NightLightMode::Schedule {
        args.extend(["-t".to_string(), night_temp, "-T".to_string(), day_temp]);
        if let (Some(lat), Some(lon)) = (
            manifest.night_light.latitude,
            manifest.night_light.longitude,
        ) {
            args.extend([
                "-l".to_string(),
                format!("{lat:.4}"),
                "-L".to_string(),
                format!("{lon:.4}"),
            ]);
        } else if is_valid_hhmm(&manifest.night_light.sunrise)
            && is_valid_hhmm(&manifest.night_light.sunset)
        {
            args.extend([
                "-S".to_string(),
                manifest.night_light.sunrise.clone(),
                "-s".to_string(),
                manifest.night_light.sunset.clone(),
            ]);
        }
    } else {
        // In manual mode, wlsunset requires -T > -t, so lock to [night_temp, night_temp + 1]
        let high_temp = (manifest.night_light.night_temp.saturating_add(1)).to_string();
        args.extend(["-t".to_string(), night_temp, "-T".to_string(), high_temp]);
    }
    args
}

fn kill_wlsunset() {
    let _ = Command::new("pkill").args(["-x", "wlsunset"]).status();
}

fn spawn_wlsunset(manifest: &ShellManifest) {
    let args = build_wlsunset_args(manifest);
    if let Err(err) = Command::new("wlsunset").args(args).spawn() {
        eprintln!("amane: failed to spawn wlsunset: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_night_light_service_initialization() {
        let manifest = ShellManifest::default();
        assert!(!manifest.night_light.enabled);
        assert_eq!(manifest.night_light.night_temp, 4000);
        assert_eq!(manifest.night_light.day_temp, 6500);
        assert_eq!(manifest.night_light.mode, NightLightMode::Manual);
        assert_eq!(manifest.night_light.sunrise, "06:30");
        assert_eq!(manifest.night_light.sunset, "18:30");
    }

    #[test]
    fn test_night_light_temp_clamping() {
        let clamped_low = 500_u32.clamp(1000, 10000);
        assert_eq!(clamped_low, 1000);
        let clamped_high = 15000_u32.clamp(1000, 10000);
        assert_eq!(clamped_high, 10000);
    }

    #[test]
    fn test_build_wlsunset_args_manual_and_schedule() {
        let mut manifest = ShellManifest::default();
        manifest.night_light.night_temp = 3500;
        assert_eq!(
            build_wlsunset_args(&manifest),
            vec!["-t", "3500", "-T", "3501"]
        );

        manifest.night_light.mode = NightLightMode::Schedule;
        manifest.night_light.sunrise = "06:15".to_string();
        manifest.night_light.sunset = "19:00".to_string();
        assert_eq!(
            build_wlsunset_args(&manifest),
            vec!["-t", "3500", "-T", "6500", "-S", "06:15", "-s", "19:00"]
        );

        assert!(is_valid_hhmm("06:30"));
        assert!(!is_valid_hhmm("25:00"));
        assert!(!is_valid_hhmm("bad"));
    }
}
