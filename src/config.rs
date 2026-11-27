use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::Value;

/// Bounds and step of the weather refresh interval, in minutes.
pub const INTERVAL_MIN: u32 = 5;
pub const INTERVAL_MAX: u32 = 50;
pub const INTERVAL_STEP: u32 = 5;

/// User settings, read from `config.json`; missing or invalid keys keep their defaults.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Config {
    pub weather: WeatherConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeatherConfig {
    pub enabled: bool,
    /// Empty lets wttr.in locate by IP.
    pub city: String,
    pub fahrenheit: bool,
    pub interval_minutes: u32,
    /// Whether hovering the pill opens its popover; otherwise only a click does.
    pub hover: bool,
}

impl WeatherConfig {
    /// Time between automatic weather refreshes, at least a minute.
    pub fn interval(&self) -> Duration {
        Duration::from_secs(u64::from(self.interval_minutes.max(1)) * 60)
    }
}

impl Default for WeatherConfig {
    fn default() -> Self {
        Self { enabled: true, city: String::new(), fahrenheit: false, interval_minutes: 10, hover: false }
    }
}

impl Config {
    pub fn load() -> Self {
        Self::load_from(&path())
    }

    pub fn load_from(path: &Path) -> Self {
        Self::from_value(&read(path))
    }

    fn from_value(value: &Value) -> Self {
        let weather = &value["weather"];
        let default = WeatherConfig::default();
        let flag = |key: &str, fallback: bool| weather[key].as_bool().unwrap_or(fallback);
        let interval = weather["interval_minutes"].as_i64().or_else(|| weather["interval_minutes"].as_f64().map(|minutes| minutes.round() as i64));
        Self {
            weather: WeatherConfig {
                enabled: flag("enabled", default.enabled),
                city: weather["city"].as_str().map_or(default.city, str::to_owned),
                fahrenheit: flag("fahrenheit", default.fahrenheit),
                interval_minutes: interval.map_or(default.interval_minutes, clamp_interval),
                hover: flag("hover", default.hover),
            },
        }
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to(&path())
    }

    /// Writes the settings into the file, keeping any keys Zehll does not know. The file is
    /// replaced atomically, so a reader never sees it half written.
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        let mut root = match read(path) {
            Value::Object(map) => map,
            _ => serde_json::Map::new(),
        };
        let weather = root.entry("weather").or_insert_with(|| Value::Object(serde_json::Map::new()));
        if !weather.is_object() {
            *weather = Value::Object(serde_json::Map::new());
        }
        let section = &self.weather;
        if let Value::Object(weather) = weather {
            weather.insert(String::from("enabled"), Value::from(section.enabled));
            weather.insert(String::from("city"), Value::from(section.city.clone()));
            weather.insert(String::from("fahrenheit"), Value::from(section.fahrenheit));
            weather.insert(String::from("interval_minutes"), Value::from(section.interval_minutes));
            weather.insert(String::from("hover"), Value::from(section.hover));
        }
        let content = serde_json::to_string_pretty(&Value::Object(root)).map_err(io::Error::other)? + "\n";

        let dir = path.parent().filter(|dir| !dir.as_os_str().is_empty()).unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir)?;
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let temp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
        if let Err(err) = std::fs::write(&temp, content).and_then(|()| std::fs::rename(&temp, path)) {
            let _ = std::fs::remove_file(&temp);
            return Err(err);
        }
        Ok(())
    }
}

/// Clamps a refresh interval to 5–50 minutes, rounded to a step of 5.
pub fn clamp_interval(minutes: i64) -> u32 {
    let minutes = minutes.clamp(INTERVAL_MIN as i64, INTERVAL_MAX as i64) as u32;
    (minutes + INTERVAL_STEP / 2) / INTERVAL_STEP * INTERVAL_STEP
}

/// The file's JSON, or `null` when it is missing or invalid.
fn read(path: &Path) -> Value {
    std::fs::read_to_string(path).ok().and_then(|content| serde_json::from_str(&content).ok()).unwrap_or_default()
}

/// Modification time of the config file, used to pick up hand edits.
pub fn modified() -> Option<SystemTime> {
    std::fs::metadata(path()).and_then(|metadata| metadata.modified()).ok()
}

pub fn path() -> PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    config.join("zehll/config.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_interval_is_in_minutes() {
        let weather = WeatherConfig { interval_minutes: 15, ..WeatherConfig::default() };
        assert_eq!(weather.interval(), std::time::Duration::from_secs(15 * 60));
    }

    /// A fresh directory under the system temp dir; tests never touch `~/.config`.
    fn scratch(name: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("zehll-config-test-{name}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn read_json(path: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn a_missing_file_gives_the_defaults() {
        let config = Config::load_from(&scratch("missing").join("config.json"));
        assert_eq!(config, Config::default());
        assert_eq!(
            config.weather,
            WeatherConfig { enabled: true, city: String::new(), fahrenheit: false, interval_minutes: 10, hover: false }
        );
    }

    #[test]
    fn invalid_json_gives_the_defaults() {
        let path = scratch("invalid").join("config.json");
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(Config::load_from(&path), Config::default());
    }

    #[test]
    fn missing_or_wrong_typed_keys_keep_their_defaults() {
        let path = scratch("partial").join("config.json");
        std::fs::write(&path, r#"{"weather": {"city": "Madrid", "fahrenheit": "yes", "hover": true, "interval_minutes": "15"}}"#).unwrap();
        let weather = Config::load_from(&path).weather;
        assert_eq!(weather, WeatherConfig { city: String::from("Madrid"), hover: true, ..WeatherConfig::default() });

        std::fs::write(&path, r#"{"weather": 3}"#).unwrap();
        assert_eq!(Config::load_from(&path), Config::default());
        std::fs::write(&path, r#"[1, 2]"#).unwrap();
        assert_eq!(Config::load_from(&path), Config::default());
    }

    #[test]
    fn a_loaded_interval_is_clamped_and_stepped() {
        let path = scratch("interval").join("config.json");
        std::fs::write(&path, r#"{"weather": {"interval_minutes": 23}}"#).unwrap();
        assert_eq!(Config::load_from(&path).weather.interval_minutes, 25);
        std::fs::write(&path, r#"{"weather": {"interval_minutes": 500}}"#).unwrap();
        assert_eq!(Config::load_from(&path).weather.interval_minutes, 50);
    }

    #[test]
    fn intervals_are_clamped_to_5_50_in_steps_of_5() {
        assert_eq!(clamp_interval(-3), 5);
        assert_eq!(clamp_interval(0), 5);
        assert_eq!(clamp_interval(5), 5);
        assert_eq!(clamp_interval(7), 5);
        assert_eq!(clamp_interval(8), 10);
        assert_eq!(clamp_interval(10), 10);
        assert_eq!(clamp_interval(47), 45);
        assert_eq!(clamp_interval(48), 50);
        assert_eq!(clamp_interval(50), 50);
        assert_eq!(clamp_interval(51), 50);
        assert_eq!(clamp_interval(i64::MAX), 50);
    }

    #[test]
    fn saving_then_loading_round_trips() {
        let path = scratch("roundtrip").join("nested/zehll/config.json");
        let config = Config {
            weather: WeatherConfig { enabled: false, city: String::from("São Paulo"), fahrenheit: true, interval_minutes: 35, hover: true },
        };
        config.save_to(&path).unwrap();
        assert_eq!(Config::load_from(&path), config);
        assert_eq!(
            read_json(&path),
            serde_json::json!({"weather": {"enabled": false, "city": "São Paulo", "fahrenheit": true, "interval_minutes": 35, "hover": true}})
        );
    }

    #[test]
    fn saving_keeps_unknown_keys() {
        let path = scratch("unknown").join("config.json");
        std::fs::write(&path, r#"{"bar": {"height": 44}, "weather": {"city": "Lima", "provider": "wttr"}}"#).unwrap();
        let mut config = Config::load_from(&path);
        config.weather.fahrenheit = true;
        config.save_to(&path).unwrap();
        let saved = read_json(&path);
        assert_eq!(saved["bar"], serde_json::json!({"height": 44}));
        assert_eq!(saved["weather"]["provider"], "wttr");
        assert_eq!(saved["weather"]["city"], "Lima");
        assert_eq!(saved["weather"]["fahrenheit"], true);
    }

    #[test]
    fn saving_over_invalid_json_writes_valid_json_and_leaves_no_temp_file() {
        let dir = scratch("atomic");
        let path = dir.join("config.json");
        std::fs::write(&path, "garbage").unwrap();
        Config::default().save_to(&path).unwrap();
        assert_eq!(read_json(&path)["weather"]["interval_minutes"], 10);
        let entries: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        assert_eq!(entries, vec![std::ffi::OsString::from("config.json")]);
    }
}
