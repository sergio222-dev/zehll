//! Settings window: a centered layer surface over `config.json`, opened with
//! `zehll:settingsToggle` or the gear button of the side panel.

use iced::keyboard::{self, key::Named};
use iced::widget::{self, Column, Space, Stack, button, column, container, row, text, text_input};
use iced::window::Id;
use iced::{Alignment, Border, Color, Element, Length, Padding, Subscription, Task};
use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption};

use crate::config::{self, Config, INTERVAL_MAX, INTERVAL_MIN, INTERVAL_STEP};
use crate::theme::Theme;
use crate::{BODY_BOLD, BODY_FONT, Bar, CONDENSED_BOLD, CONDENSED_HEAVY, MONO, MONO_VALUE, Message, OpenPanel, Surface, glow_style, hyprland, line, panel_style, shape};

const SIZE: (u32, u32) = (780, 540);
const NAV_WIDTH: f32 = 210.0;
const NAMESPACE: &str = "zehll-settings";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    Bar,
    #[default]
    Services,
    Appearance,
    About,
}

impl Page {
    const ALL: [Page; 4] = [Page::Bar, Page::Services, Page::Appearance, Page::About];

    fn label(self) -> &'static str {
        match self {
            Page::Bar => "BAR",
            Page::Services => "SERVICES",
            Page::Appearance => "APPEARANCE",
            Page::About => "ABOUT",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Page::Bar => "toolbar",
            Page::Services => "cloud",
            Page::Appearance => "palette",
            Page::About => "info",
        }
    }
}

/// Settings window state; the settings themselves live in `Bar::config`.
#[derive(Default)]
pub struct Settings {
    pub page: Page,
    /// The city being typed, saved on Enter and when the window closes.
    pub city: String,
    pub surface: Option<OpenPanel>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Close,
    Page(Page),
    CityInput(String),
    CommitCity,
    Enabled(bool),
    Hover(bool),
    Fahrenheit(bool),
    /// Steps the refresh interval by this many steps of 5 minutes.
    Interval(i32),
    OpenConfigFile,
}

pub fn toggle(bar: &mut Bar) -> Task<Message> {
    match bar.settings.surface {
        Some(_) => close(bar),
        None => open(bar),
    }
}

/// Opens the window centered on the focused monitor, like the launcher, closing every popover.
fn open(bar: &mut Bar) -> Task<Message> {
    let Some(output) = hyprland::focused_monitor() else {
        return Task::none();
    };
    bar.settings.city = bar.config.weather.city.clone();
    let surface = NewLayerShellSettings {
        size: crate::layer_size(SIZE),
        layer: Layer::Overlay,
        // No anchor centers it on the output.
        anchor: Anchor::empty(),
        exclusive_zone: Some(0),
        margin: None,
        keyboard_interactivity: KeyboardInteractivity::Exclusive,
        output_option: OutputOption::OutputName(output.clone()),
        events_transparent: false,
        namespace: Some(String::from(NAMESPACE)),
        blur_option: Default::default(),
    };
    let open = OpenPanel { panel: Id::unique(), catcher: Id::unique() };
    bar.surfaces.insert(open.catcher, Surface::Catcher);
    bar.surfaces.insert(open.panel, Surface::Settings);
    let task = Task::done(Message::NewLayerShell { settings: crate::catcher_settings(output, "zehll-settings-catcher"), id: open.catcher })
        .chain(Task::done(Message::NewLayerShell { settings: surface, id: open.panel }));
    bar.settings.surface = Some(open);
    Task::batch([
        crate::close_panel(bar),
        crate::close_calendar(bar),
        crate::close_media(bar),
        crate::close_system(bar),
        crate::close_weather(bar),
        crate::close_launcher(bar),
        Task::done(Message::HideTooltip),
        task,
    ])
}

/// Closes the window, saving the city being typed.
pub fn close(bar: &mut Bar) -> Task<Message> {
    let Some(open) = bar.settings.surface.take() else {
        return Task::none();
    };
    commit_city(bar);
    Task::batch([open.panel, open.catcher].map(|id| match bar.surfaces.contains_key(&id) {
        true => Task::done(Message::RemoveWindow(id)),
        false => Task::none(),
    }))
}

/// Whether `id` is the window or its click catcher, for surfaces the compositor closed.
pub fn owns(bar: &Bar, id: Id) -> bool {
    bar.settings.surface.as_ref().is_some_and(|open| open.panel == id || open.catcher == id)
}

pub fn update(bar: &mut Bar, message: Msg) -> Task<Message> {
    match message {
        Msg::Close => return close(bar),
        Msg::Page(page) => bar.settings.page = page,
        Msg::CityInput(city) => bar.settings.city = city,
        Msg::CommitCity => commit_city(bar),
        Msg::Enabled(enabled) => {
            bar.config.weather.enabled = enabled;
            save(bar);
        }
        Msg::Hover(hover) => {
            bar.config.weather.hover = hover;
            save(bar);
        }
        Msg::Fahrenheit(fahrenheit) => {
            bar.config.weather.fahrenheit = fahrenheit;
            save(bar);
        }
        Msg::Interval(steps) => {
            bar.config.weather.interval_minutes = step_interval(bar.config.weather.interval_minutes, steps);
            save(bar);
        }
        Msg::OpenConfigFile => {
            let path = config::path();
            if !path.exists() {
                save(bar);
            }
            if let Err(err) = crate::system::spawn("xdg-open", &[&path.to_string_lossy()]) {
                eprintln!("zehll: cannot start xdg-open: {err}");
            }
            return close(bar);
        }
    }
    Task::none()
}

/// Picks up hand edits of the config file. Our own saves already recorded their mtime.
pub fn reload_if_changed(bar: &mut Bar) {
    let modified = config::modified();
    if modified == bar.config_modified {
        return;
    }
    bar.config_modified = modified;
    bar.config = Config::load();
    bar.settings.city = bar.config.weather.city.clone();
}

/// Escape closes the window. It is caught on release: the city field takes the press.
pub fn keys(bar: &Bar) -> Subscription<Message> {
    match bar.settings.surface {
        Some(_) => iced::event::listen_with(|event, _, _| match event {
            iced::Event::Keyboard(keyboard::Event::KeyReleased { key: keyboard::Key::Named(Named::Escape), .. }) => {
                Some(Message::Settings(Msg::Close))
            }
            _ => None,
        }),
        None => Subscription::none(),
    }
}

fn step_interval(minutes: u32, steps: i32) -> u32 {
    config::clamp_interval(i64::from(minutes) + i64::from(steps) * i64::from(INTERVAL_STEP))
}

fn commit_city(bar: &mut Bar) {
    let city = bar.settings.city.trim().to_owned();
    if city != bar.config.weather.city {
        bar.config.weather.city = city;
        save(bar);
    }
}

fn save(bar: &mut Bar) {
    if let Err(err) = bar.config.save() {
        eprintln!("zehll: cannot save {}: {err}", config::path().display());
    }
    // Our own write is not a hand edit to reload.
    bar.config_modified = config::modified();
}

fn display_path() -> String {
    let path = config::path().to_string_lossy().into_owned();
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() && path.starts_with(&home) => format!("~{}", &path[home.len()..]),
        _ => path,
    }
}

pub fn city_input_id() -> widget::Id {
    widget::Id::new("settings-city")
}

pub fn view(bar: &Bar) -> Element<'_, Message> {
    let theme = bar.theme;
    let page: Element<'_, Message> = match bar.settings.page {
        Page::Services => services(bar),
        Page::About => about(theme),
        page => coming_soon(theme, page),
    };
    let divider = container(Space::new()).width(1).height(Length::Fill).style(move |_| container::background(theme.border));
    let content = row![nav(bar), divider, container(page).width(Length::Fill).height(Length::Fill)];
    let background = container(Space::new()).width(Length::Fill).height(Length::Fill).style(move |_| panel_style(theme));
    Stack::new()
        .push(background)
        .push(content)
        .push(crate::shape(shape::Kind::Brackets { arm: 18.0, width: 2.0 }, theme.accent))
        .into()
}

fn nav(bar: &Bar) -> Element<'_, Message> {
    let theme = bar.theme;
    let header = container(text("ZEHLL SETTINGS").font(CONDENSED_HEAVY).size(18).color(theme.accent)).padding(Padding { top: 22.0, right: 18.0, bottom: 18.0, left: 20.0 });
    let pages = Column::with_children(Page::ALL.map(|page| nav_item(theme, page, page == bar.settings.page))).spacing(2);

    let config_button = button(
        container(row![crate::icon_sized("description", 16.0), text("CONFIG FILE").font(CONDENSED_BOLD).size(14)].spacing(8).align_y(Alignment::Center))
            .center_x(Length::Fill)
            .center_y(34),
    )
    .on_press(Message::Settings(Msg::OpenConfigFile))
    .padding(0)
    .width(Length::Fill)
    .style(move |_, status| bordered(theme, status));
    let footer = column![config_button, text(display_path()).font(MONO).size(11).color(theme.text_dim)].spacing(8).padding(Padding { top: 0.0, right: 16.0, bottom: 18.0, left: 16.0 });

    let rail = column![header, pages, Space::new().height(Length::Fill), footer].width(NAV_WIDTH).height(Length::Fill);
    container(rail).style(move |_| container::background(theme.bar_background)).into()
}

fn nav_item<'a>(theme: Theme, page: Page, selected: bool) -> Element<'a, Message> {
    let color = if selected { theme.text } else { theme.text_muted };
    // The selected page has a glowing bar on its inner edge.
    let inset = container(Space::new()).width(3).height(Length::Fill).style(move |_| container::Style {
        background: selected.then(|| theme.glow.into()),
        shadow: iced::Shadow { color: if selected { Color { a: 0.6, ..theme.glow } } else { Color::TRANSPARENT }, blur_radius: 8.0, ..Default::default() },
        ..Default::default()
    });
    let label = row![
        text(page.icon()).font(crate::ICON_FONT).size(18).color(if selected { theme.glow } else { color }).shaping(text::Shaping::Advanced),
        text(page.label()).font(CONDENSED_BOLD).size(15).color(color),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    let content = row![inset, container(label).padding([0, 17]).center_y(Length::Fill)].height(40);
    button(content)
        .on_press(Message::Settings(Msg::Page(page)))
        .padding(0)
        .width(Length::Fill)
        .style(move |_, status| {
            let status = if selected { button::Status::Hovered } else { status };
            let mut style = glow_style(theme, status, 0.0);
            // A flat highlight: the inset bar carries the glow.
            style.border = Border::default();
            style.shadow = iced::Shadow::default();
            style
        })
        .into()
}

fn page_header<'a>(theme: Theme, section: &'a str, title: &'a str) -> Element<'a, Message> {
    let titles = column![text(section).font(CONDENSED_BOLD).size(12).color(theme.text_muted), text(title).font(CONDENSED_HEAVY).size(30).color(theme.text)].spacing(2);
    row![titles, Space::new().width(Length::Fill), text("Changes apply at once and are saved").font(BODY_FONT).size(12).color(theme.text_muted)]
        .align_y(Alignment::End)
        .into()
}

fn services(bar: &Bar) -> Element<'_, Message> {
    let theme = bar.theme;
    let weather = &bar.config.weather;
    let city = text_input("Automatic", &bar.settings.city)
        .id(city_input_id())
        .on_input(|city| Message::Settings(Msg::CityInput(city)))
        .on_submit(Message::Settings(Msg::CommitCity))
        .font(BODY_FONT)
        .size(14)
        .padding([7, 10])
        .width(240)
        .style(move |_, status| text_input::Style {
            background: theme.bar_background.into(),
            border: Border {
                color: if matches!(status, text_input::Status::Focused { .. }) { theme.glow } else { theme.border },
                width: 1.0,
                radius: 0.0.into(),
            },
            icon: theme.text_muted,
            placeholder: theme.text_dim,
            value: theme.text,
            selection: Color { a: 0.3, ..theme.glow },
        });
    let units = row![
        segment(theme, "METRIC °C", !weather.fahrenheit, Msg::Fahrenheit(false)),
        segment(theme, "IMPERIAL °F", weather.fahrenheit, Msg::Fahrenheit(true)),
    ];
    let rows = column![
        setting_row(theme, "Show weather in bar", None, switch(theme, weather.enabled, Msg::Enabled(!weather.enabled))),
        setting_row(theme, "Weather popover on hover", Some("Off: opens on click only"), switch(theme, weather.hover, Msg::Hover(!weather.hover))),
        setting_row(theme, "City", Some("Leave empty to locate by IP"), city.into()),
        setting_row(theme, "Units", None, units.into()),
        setting_row(theme, "Refresh every", None, stepper(theme, weather.interval_minutes)),
    ]
    .spacing(6);
    column![page_header(theme, "SERVICES", "Weather"), line(theme.border), rows].spacing(16).padding([24, 28]).into()
}

fn setting_row<'a>(theme: Theme, label: &'a str, hint: Option<&'a str>, control: Element<'a, Message>) -> Element<'a, Message> {
    let mut labels = Column::new().push(text(label).font(BODY_BOLD).size(15).color(theme.text)).spacing(2);
    if let Some(hint) = hint {
        labels = labels.push(text(hint).font(BODY_FONT).size(12).color(theme.text_muted));
    }
    container(row![labels, Space::new().width(Length::Fill), control].align_y(Alignment::Center))
        .padding([0, 16])
        .center_y(58)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(theme.section_background.into()),
            border: Border { color: theme.border, width: 1.0, radius: 0.0.into() },
            ..Default::default()
        })
        .into()
}

fn switch<'a>(theme: Theme, on: bool, message: Msg) -> Element<'a, Message> {
    let knob = container(Space::new().width(14).height(14)).style(move |_| container::background(if on { theme.on_accent } else { theme.text_muted }));
    let track = container(knob)
        .width(42)
        .height(22)
        .padding(4)
        .align_x(if on { Alignment::End } else { Alignment::Start })
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(if on { theme.accent } else { theme.bar_background }.into()),
            border: Border { color: if on { theme.accent } else { theme.border }, width: 1.0, radius: 0.0.into() },
            ..Default::default()
        });
    button(track).on_press(Message::Settings(message)).padding(0).style(|_, _| button::Style::default()).into()
}

fn segment<'a>(theme: Theme, label: &'a str, selected: bool, message: Msg) -> Element<'a, Message> {
    let color = if selected { theme.on_accent } else { theme.text_muted };
    button(container(text(label).font(CONDENSED_BOLD).size(13).color(color)).padding([0, 12]).center_y(30))
        .on_press(Message::Settings(message))
        .padding(0)
        .style(move |_, status| match selected {
            true => button::Style { background: Some(theme.accent.into()), border: Border { color: theme.accent, width: 1.0, radius: 0.0.into() }, ..Default::default() },
            false => bordered(theme, status),
        })
        .into()
}

fn stepper<'a>(theme: Theme, minutes: u32) -> Element<'a, Message> {
    let step = |icon: &'static str, steps: i32, enabled: bool| {
        button(container(crate::icon_sized(icon, 16.0)).center(30))
            .on_press_maybe(enabled.then_some(Message::Settings(Msg::Interval(steps))))
            .padding(0)
            .style(move |_, status| bordered(theme, status))
    };
    let value = container(text(format!("{minutes} MIN")).font(MONO_VALUE).size(13).color(theme.text)).center_x(72).center_y(30);
    row![step("remove", -1, minutes > INTERVAL_MIN), value, step("add", 1, minutes < INTERVAL_MAX)].align_y(Alignment::Center).into()
}

/// The glow hover of the HUD with a border at rest.
fn bordered(theme: Theme, status: button::Status) -> button::Style {
    let mut style = glow_style(theme, status, 8.0);
    if style.border.width == 0.0 {
        style.border = Border { color: theme.border, width: 1.0, radius: 0.0.into() };
    }
    style
}

fn coming_soon<'a>(theme: Theme, page: Page) -> Element<'a, Message> {
    let body = column![
        text(page.icon()).font(crate::ICON_FONT).size(40).color(theme.text_dim).shaping(text::Shaping::Advanced),
        text("Coming soon").font(CONDENSED_BOLD).size(16).color(theme.text_muted),
    ]
    .spacing(10)
    .align_x(Alignment::Center);
    column![page_header(theme, page.label(), "Coming soon"), line(theme.border), container(body).center(Length::Fill)].spacing(16).padding([24, 28]).into()
}

fn about<'a>(theme: Theme) -> Element<'a, Message> {
    let body = column![
        text("ZEHLL").font(CONDENSED_HEAVY).size(40).color(theme.accent),
        text(format!("Version {}", env!("CARGO_PKG_VERSION"))).font(MONO).size(13).color(theme.text_muted),
    ]
    .spacing(6)
    .align_x(Alignment::Center);
    column![page_header(theme, "ABOUT", "Zehll"), line(theme.border), container(body).center(Length::Fill)].spacing(16).padding([24, 28]).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stepper_moves_by_5_minutes_within_5_50() {
        assert_eq!(step_interval(10, 1), 15);
        assert_eq!(step_interval(10, -1), 5);
        assert_eq!(step_interval(5, -1), 5);
        assert_eq!(step_interval(50, 1), 50);
    }
}
