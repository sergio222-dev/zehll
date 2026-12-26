//! Weather pill and popover, with data from wttr.in like ii.

use std::process::Stdio;

use chrono::{DateTime, Local};
use iced::widget::{Column, Row, Space, Stack, button, column, container, mouse_area, row, text};
use iced::{Alignment, Border, Color, Element, Length, Shadow};
use tokio::process::Command;

use crate::config::WeatherConfig;
use crate::{BODY_FONT, Bar, CONDENSED, CONDENSED_BOLD, Message, PILL_BACKGROUND, glow_style, icon_sized, panel_style, shape};

pub const WIDTH: u32 = 520;
pub const HEIGHT: u32 = 300;
const PADDING: f32 = 18.0;
const PILL_HEIGHT: f32 = 30.0;
const CELL_HEIGHT: f32 = 50.0;
// curl gives up on a stuck request, so a refresh always ends and the pill leaves loading.
const FETCH_TIMEOUT: &str = "15";

/// Current conditions from wttr.in's `j1` format, kept as the strings it sends.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub area: String,
    pub code: u32,
    pub description: String,
    pub temp_c: String,
    pub temp_f: String,
    pub feels_c: String,
    pub feels_f: String,
    pub uv: String,
    pub wind_kmph: String,
    pub wind_mph: String,
    pub wind_direction: String,
    pub precip_mm: String,
    pub precip_in: String,
    pub humidity: String,
    pub visibility_km: String,
    pub visibility_mi: String,
    pub pressure_hpa: String,
    pub pressure_in: String,
    // 24 h, as `05:41`.
    pub sunrise: String,
    pub sunset: String,
}

/// The last report and how it was fetched.
#[derive(Debug, Clone, Default)]
pub struct Weather {
    pub report: Option<Report>,
    pub updated: Option<DateTime<Local>>,
    // The last fetch failed; the report shown is the previous one.
    pub stale: bool,
    pub loading: bool,
}

impl Weather {
    /// Takes a fetch's result: a report replaces the last one, a failure keeps it as stale.
    pub fn apply(&mut self, report: Option<Report>, now: DateTime<Local>) {
        self.loading = false;
        match report {
            Some(report) => {
                self.report = Some(report);
                self.updated = Some(now);
                self.stale = false;
            }
            None => self.stale = true,
        }
    }
}

/// Whether a config change needs a new fetch: the city changed, or weather was just turned on.
pub fn needs_refetch(before: &WeatherConfig, after: &WeatherConfig) -> bool {
    after.enabled && (!before.enabled || before.city != after.city)
}

/// Fetches and parses `url` with curl; `None` when either fails.
pub async fn fetch(url: String) -> Option<Report> {
    let output = Command::new("curl")
        .args(["-s", "--max-time", FETCH_TIMEOUT, &url])
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await;
    let output = match output {
        Ok(output) => output,
        Err(err) => {
            eprintln!("zehll: cannot run curl for the weather: {err}");
            return None;
        }
    };
    let report = parse(&String::from_utf8_lossy(&output.stdout));
    if report.is_none() {
        eprintln!("zehll: weather fetch failed (curl exit {:?})", output.status.code());
    }
    report
}

/// wttr.in's `j1` URL for `city`; an empty city lets wttr.in locate by IP.
pub fn url(city: &str) -> String {
    let words: Vec<String> = city.split_whitespace().map(encode).collect();
    format!("https://wttr.in/{}?format=j1", words.join("+"))
}

/// Percent-encodes everything but unreserved characters and commas.
fn encode(word: &str) -> String {
    word.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b',' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Reads wttr.in's `j1` reply; `None` without a current condition.
pub fn parse(json: &str) -> Option<Report> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let current = value["current_condition"].get(0)?;
    let field = |key: &str| current[key].as_str().unwrap_or_default().trim().to_string();
    let temp_c = field("temp_C");
    if temp_c.is_empty() {
        return None;
    }
    let astronomy = &value["weather"][0]["astronomy"][0];
    let time = |key: &str| {
        let raw = astronomy[key].as_str().unwrap_or_default().trim();
        to_24h(raw).unwrap_or_else(|| raw.to_string())
    };
    Some(Report {
        area: value["nearest_area"][0]["areaName"][0]["value"].as_str().unwrap_or_default().to_string(),
        code: field("weatherCode").parse().unwrap_or_default(),
        description: current["weatherDesc"][0]["value"].as_str().unwrap_or_default().trim().to_string(),
        temp_c,
        temp_f: field("temp_F"),
        feels_c: field("FeelsLikeC"),
        feels_f: field("FeelsLikeF"),
        uv: field("uvIndex"),
        wind_kmph: field("windspeedKmph"),
        wind_mph: field("windspeedMiles"),
        wind_direction: field("winddir16Point"),
        precip_mm: field("precipMM"),
        precip_in: field("precipInches"),
        humidity: field("humidity"),
        visibility_km: field("visibility"),
        visibility_mi: field("visibilityMiles"),
        pressure_hpa: field("pressure"),
        pressure_in: field("pressureInches"),
        sunrise: time("sunrise"),
        sunset: time("sunset"),
    })
}

/// `05:41 AM` as `05:41`; `None` for anything else, such as wttr.in's `No sunrise`.
pub fn to_24h(time: &str) -> Option<String> {
    let time = chrono::NaiveTime::parse_from_str(time.trim(), "%I:%M %p").ok()?;
    Some(time.format("%H:%M").to_string())
}

/// Material Symbols glyph for a wttr.in `weatherCode`.
pub fn icon(code: u32, night: bool) -> &'static str {
    match code {
        113 if night => "clear_night",
        113 => "sunny",
        116 if night => "partly_cloudy_night",
        116 => "partly_cloudy_day",
        143 | 248 | 260 => "foggy",
        200 | 386..=395 => "thunderstorm",
        179 | 182 | 185 | 227 | 230 | 317..=350 | 362..=377 => "weather_snowy",
        176 | 263..=314 | 353..=359 => "rainy",
        _ => "cloud",
    }
}

/// Before sunrise or from sunset on; daytime when either time is unknown.
pub fn is_night(report: &Report, time: chrono::NaiveTime) -> bool {
    let parse = |value: &str| chrono::NaiveTime::parse_from_str(value, "%H:%M").ok();
    match (parse(&report.sunrise), parse(&report.sunset)) {
        (Some(sunrise), Some(sunset)) => time < sunrise || time >= sunset,
        _ => false,
    }
}

/// The popover's eight metrics, as label and value in the chosen units.
pub fn metrics(report: &Report, fahrenheit: bool) -> [(&'static str, String); 8] {
    let unit = |metric: &str, imperial: &str, value: (&str, &str)| match fahrenheit {
        true => format!("{} {imperial}", value.1),
        false => format!("{} {metric}", value.0),
    };
    let wind = unit("km/h", "mph", (&report.wind_kmph, &report.wind_mph));
    [
        ("UV INDEX", report.uv.clone()),
        ("WIND", format!("{wind} {}", report.wind_direction).trim_end().to_string()),
        ("PRECIPITATION", unit("mm", "in", (&report.precip_mm, &report.precip_in))),
        ("HUMIDITY", format!("{}%", report.humidity)),
        ("VISIBILITY", unit("km", "mi", (&report.visibility_km, &report.visibility_mi))),
        ("PRESSURE", unit("hPa", "inHg", (&report.pressure_hpa, &report.pressure_in))),
        ("SUNRISE", report.sunrise.clone()),
        ("SUNSET", report.sunset.clone()),
    ]
}

fn temperature(report: &Report, fahrenheit: bool) -> &str {
    if fahrenheit { &report.temp_f } else { &report.temp_c }
}

fn glyph(report: &Report, now: DateTime<Local>) -> &'static str {
    icon(report.code, is_night(report, now.time()))
}

/// Condition icon and temperature; `--°` until the first report. Click opens the popover,
/// right-click refreshes, hovering opens it when the config asks for it. Hidden when disabled.
pub fn bar_button(bar: &Bar) -> Option<Element<'_, Message>> {
    let settings = &bar.config.weather;
    if !settings.enabled {
        return None;
    }
    let theme = bar.theme;
    let open = bar.weather_popover.is_some();
    let stale = bar.weather.stale;
    let (glyph, label) = match &bar.weather.report {
        Some(report) => (glyph(report, bar.now), format!("{}°", temperature(report, settings.fahrenheit))),
        None => ("thermostat", String::from("--°")),
    };
    let content = row![icon_sized(glyph, 17.0), text(label).font(CONDENSED_BOLD).size(16)].spacing(6).align_y(Alignment::Center);
    let pill = button(container(content).padding([0, 12]).center_y(PILL_HEIGHT))
        .on_press(Message::ToggleWeather)
        .padding(0)
        .style(move |_, status| {
            let mut style = glow_style(theme, status, 10.0);
            if open && style.border.width == 0.0 {
                style.background = Some(Color { a: 0.12, ..theme.glow }.into());
                style.border = Border { color: theme.glow, width: 1.0, radius: 0.0.into() };
                style.shadow = Shadow { color: Color { a: 0.45, ..theme.glow }, blur_radius: 10.0, ..Default::default() };
            }
            if style.background.is_none() {
                style.background = Some(PILL_BACKGROUND.into());
            }
            if style.border.width == 0.0 {
                style.border = Border { color: theme.border, width: 1.0, radius: 0.0.into() };
            }
            // A failed refresh dims the old reading; loading dims the placeholder.
            if stale || bar.weather.report.is_none() {
                style.text_color = theme.text_dim;
            }
            style
        });
    Some(mouse_area(pill).on_right_press(Message::RefreshWeather).on_enter(Message::HoverWeather).into())
}

/// Location, temperature, condition, the eight metrics, when it was updated and REFRESH.
pub fn view(bar: &Bar) -> Element<'_, Message> {
    let theme = bar.theme;
    let fahrenheit = bar.config.weather.fahrenheit;
    let muted = |content: Element<'static, Message>| {
        container(content).style(move |_| container::Style { text_color: Some(theme.text_muted), ..Default::default() })
    };
    let body: Element<'_, Message> = match &bar.weather.report {
        Some(report) => {
            let location = row![
                muted(icon_sized("location_on", 15.0)),
                text(report.area.to_uppercase()).font(CONDENSED_BOLD).size(14).color(theme.text_muted).wrapping(text::Wrapping::None),
            ]
            .spacing(6)
            .align_y(Alignment::Center);
            let feels = if fahrenheit { &report.feels_f } else { &report.feels_c };
            let condition = column![
                text(&report.description).font(crate::BODY_BOLD).size(16).wrapping(text::Wrapping::None),
                text(format!("Feels like {feels}°")).font(BODY_FONT).size(13).color(theme.text_muted),
            ]
            .spacing(2);
            let big = text(format!("{}°{}", temperature(report, fahrenheit), if fahrenheit { "F" } else { "C" }))
                .font(CONDENSED_BOLD)
                .size(56)
                .color(if bar.weather.stale { theme.text_dim } else { theme.text });
            let accent = container(icon_sized(glyph(report, bar.now), 48.0))
                .style(move |_| container::Style { text_color: Some(theme.accent), ..Default::default() });
            let headline = row![big, condition, Space::new().width(Length::Fill), accent].spacing(16).align_y(Alignment::Center);
            let cells = metrics(report, fahrenheit).map(|(label, value)| {
                let cell = column![
                    text(label).font(CONDENSED).size(12).color(theme.text_muted),
                    text(value).font(CONDENSED_BOLD).size(18).wrapping(text::Wrapping::None),
                ]
                .spacing(2);
                container(cell)
                    .padding([6, 10])
                    .width(Length::Fill)
                    .height(CELL_HEIGHT)
                    .clip(true)
                    .style(move |_| container::Style {
                        background: Some(theme.section_background.into()),
                        border: Border { color: theme.border, width: 1.0, radius: 0.0.into() },
                        ..Default::default()
                    })
                    .into()
            });
            let mut cells = cells.into_iter();
            let mut grid = Column::new().spacing(6);
            for _ in 0..2 {
                grid = grid.push(Row::with_children(cells.by_ref().take(4)).spacing(6));
            }
            column![location, headline, grid].spacing(10).into()
        }
        None => {
            let message = match bar.weather.loading {
                true => "Loading the weather…",
                false => "No weather yet: wttr.in did not answer",
            };
            container(text(message).font(BODY_FONT).size(14).color(theme.text_muted)).center(Length::Fill).into()
        }
    };
    let updated = match bar.weather.updated {
        Some(time) => format!("UPDATED {}", time.format("%H:%M")),
        None => String::from("UPDATED --:--"),
    };
    let updated = match bar.weather.stale {
        true => format!("{updated} · STALE · WTTR.IN"),
        false => format!("{updated} · WTTR.IN"),
    };
    let refresh = button(
        container(text(if bar.weather.loading { "REFRESHING" } else { "REFRESH" }).font(CONDENSED_BOLD).size(13))
            .padding([0, 12])
            .center_y(28),
    )
    .on_press_maybe((!bar.weather.loading).then_some(Message::RefreshWeather))
    .padding(0)
    .style(move |_, status| {
        let mut style = glow_style(theme, status, 8.0);
        if style.border.width == 0.0 {
            style.border = Border { color: theme.bracket, width: 1.0, radius: 0.0.into() };
        }
        style
    });
    let footer = row![
        text(updated).font(CONDENSED).size(12).color(theme.text_dim),
        Space::new().width(Length::Fill),
        refresh,
    ]
    .align_y(Alignment::Center);
    let background = container(Space::new()).width(Length::Fill).height(Length::Fill).style(move |_| panel_style(theme));
    Stack::new()
        .push(background)
        .push(
            container(column![container(body).height(Length::Fill), footer].spacing(10))
                .padding(PADDING)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .push(shape(crate::shape::Kind::Brackets { arm: 18.0, width: 2.0 }, theme.accent))
        .into()
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    const J1: &str = r#"{
        "current_condition": [{
            "FeelsLikeC": "19", "FeelsLikeF": "66", "humidity": "64", "precipInches": "0.0",
            "precipMM": "0.4", "pressure": "1015", "pressureInches": "30", "temp_C": "21",
            "temp_F": "70", "uvIndex": "3", "visibility": "10", "visibilityMiles": "6",
            "weatherCode": "116", "weatherDesc": [{"value": "Partly cloudy"}],
            "winddir16Point": "SW", "windspeedKmph": "12", "windspeedMiles": "7"
        }],
        "nearest_area": [{"areaName": [{"value": "Buenos Aires"}]}],
        "weather": [{"astronomy": [{"sunrise": "05:41 AM", "sunset": "07:58 PM"}]}]
    }"#;

    #[test]
    fn parses_the_current_condition_area_and_astronomy() {
        let report = parse(J1).expect("report");
        assert_eq!(report.area, "Buenos Aires");
        assert_eq!(report.code, 116);
        assert_eq!(report.description, "Partly cloudy");
        assert_eq!((report.temp_c.as_str(), report.temp_f.as_str()), ("21", "70"));
        assert_eq!((report.feels_c.as_str(), report.feels_f.as_str()), ("19", "66"));
        assert_eq!(report.sunrise, "05:41");
        assert_eq!(report.sunset, "19:58");
    }

    #[test]
    fn metrics_are_metric_by_default_and_imperial_when_asked() {
        let report = parse(J1).expect("report");
        let values = |fahrenheit| metrics(&report, fahrenheit).map(|(_, value)| value);
        assert_eq!(
            values(false),
            ["3", "12 km/h SW", "0.4 mm", "64%", "10 km", "1015 hPa", "05:41", "19:58"].map(String::from)
        );
        assert_eq!(values(true), ["3", "7 mph SW", "0.0 in", "64%", "6 mi", "30 inHg", "05:41", "19:58"].map(String::from));
        let labels = metrics(&report, false).map(|(label, _)| label);
        assert_eq!(labels, ["UV INDEX", "WIND", "PRECIPITATION", "HUMIDITY", "VISIBILITY", "PRESSURE", "SUNRISE", "SUNSET"]);
    }

    #[test]
    fn rejects_a_reply_without_a_current_condition() {
        assert_eq!(parse(""), None);
        assert_eq!(parse("Unknown location"), None);
        assert_eq!(parse(r#"{"current_condition": []}"#), None);
    }

    #[test]
    fn converts_twelve_hour_times_to_twenty_four() {
        assert_eq!(to_24h("05:41 AM").as_deref(), Some("05:41"));
        assert_eq!(to_24h("07:58 PM").as_deref(), Some("19:58"));
        assert_eq!(to_24h("12:05 AM").as_deref(), Some("00:05"));
        assert_eq!(to_24h("12:30 PM").as_deref(), Some("12:30"));
        assert_eq!(to_24h("No sunrise"), None);
    }

    #[test]
    fn encodes_the_city_into_the_url() {
        assert_eq!(url(""), "https://wttr.in/?format=j1");
        assert_eq!(url("   "), "https://wttr.in/?format=j1");
        assert_eq!(url("  Buenos   Aires "), "https://wttr.in/Buenos+Aires?format=j1");
        assert_eq!(url("São Paulo"), "https://wttr.in/S%C3%A3o+Paulo?format=j1");
        assert_eq!(url("a?b#c&d/e"), "https://wttr.in/a%3Fb%23c%26d%2Fe?format=j1");
    }

    #[test]
    fn maps_weather_codes_to_icons() {
        assert_eq!(icon(113, false), "sunny");
        assert_eq!(icon(113, true), "clear_night");
        assert_eq!(icon(116, false), "partly_cloudy_day");
        assert_eq!(icon(116, true), "partly_cloudy_night");
        for code in [119, 122] {
            assert_eq!(icon(code, false), "cloud", "{code}");
        }
        for code in [143, 248, 260] {
            assert_eq!(icon(code, false), "foggy", "{code}");
        }
        for code in [176, 263, 266, 293, 308, 353, 359] {
            assert_eq!(icon(code, false), "rainy", "{code}");
        }
        for code in [200, 386, 389, 392, 395] {
            assert_eq!(icon(code, true), "thunderstorm", "{code}");
        }
        for code in [179, 182, 227, 230, 317, 338, 350, 362, 377] {
            assert_eq!(icon(code, false), "weather_snowy", "{code}");
        }
        assert_eq!(icon(999, false), "cloud");
    }

    #[test]
    fn a_failed_fetch_keeps_the_last_report_and_marks_it_stale() {
        let first = Local.with_ymd_and_hms(2026, 11, 27, 14, 0, 0).unwrap();
        let later = Local.with_ymd_and_hms(2026, 11, 27, 14, 10, 0).unwrap();
        let mut weather = Weather { loading: true, ..Default::default() };
        let report = parse(J1).expect("report");
        weather.apply(Some(report.clone()), first);
        assert_eq!(weather.report.as_ref(), Some(&report));
        assert_eq!(weather.updated, Some(first));
        assert!(!weather.stale && !weather.loading);

        weather.loading = true;
        weather.apply(None, later);
        assert_eq!(weather.report.as_ref(), Some(&report));
        assert_eq!(weather.updated, Some(first));
        assert!(weather.stale && !weather.loading);

        weather.apply(Some(report.clone()), later);
        assert!(!weather.stale);
        assert_eq!(weather.updated, Some(later));
    }

    #[test]
    fn night_is_before_sunrise_or_after_sunset() {
        let report = parse(J1).expect("report");
        let at = |hour, minute| chrono::NaiveTime::from_hms_opt(hour, minute, 0).unwrap();
        assert!(is_night(&report, at(5, 0)));
        assert!(!is_night(&report, at(5, 41)));
        assert!(!is_night(&report, at(19, 57)));
        assert!(is_night(&report, at(19, 58)));
    }

    #[test]
    fn refetches_when_the_city_changes_or_weather_turns_on() {
        let before = WeatherConfig::default();
        let city = WeatherConfig { city: "Lima".into(), ..before.clone() };
        assert!(needs_refetch(&before, &city));
        let off = WeatherConfig { enabled: false, ..before.clone() };
        assert!(needs_refetch(&off, &before));
        // Units and interval change only how the report is shown or how often it is fetched.
        assert!(!needs_refetch(&before, &WeatherConfig { fahrenheit: true, interval_minutes: 20, hover: true, ..before.clone() }));
        // Nothing to fetch while disabled.
        assert!(!needs_refetch(&before, &WeatherConfig { city: "Lima".into(), ..off }));
    }
}
