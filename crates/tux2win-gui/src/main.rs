mod i18n;
mod window;
mod worker;

use gtk::prelude::*;
use libadwaita as adw;
use window::Tux2WinWindow;

const APP_ID: &str = "io.github.jairojeffersont.tux2win";

fn main() -> gtk::glib::ExitCode {
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .build();

    app.connect_startup(|_| {
        let style_manager = adw::StyleManager::default();
        style_manager.set_color_scheme(adw::ColorScheme::Default);
    });

    app.connect_activate(|app| {
        let win = Tux2WinWindow::new(app);
        win.present();
    });

    app.run()
}
