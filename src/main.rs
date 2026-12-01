// SPDX-License-Identifier: MPL-2.0

mod app;
mod config;
mod game;
mod i18n;

fn main() -> cosmic::iced::Result {
    // Get the system's preferred languages.
    let requested_languages = i18n_embed::DesktopLanguageRequester::requested_languages();

    // Enable localizations to be applied.
    i18n::init(&requested_languages);

    // Settings for configuring the application window and iced runtime.
    let settings = cosmic::app::Settings::default()
        .size(cosmic::iced::Size::new(920.0, 680.0))
        .size_limits(
            cosmic::iced::Limits::NONE
                .min_width(700.0)
                .min_height(480.0),
        );

    // Starts the application's event loop with `()` as the application's flags.
    cosmic::app::run::<app::AppModel>(settings, ())
}
