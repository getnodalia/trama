//! The loading banner: Trama's icon beside Kandinsky's *Composition 8* while the window gets
//! ready. The Nodalia apps share it (`nodalia-splash`).

use nodalia_splash::{Colors, Splash};
use trama_ui_egui::theme::{self, Tokens};

const BACKDROP: &[u8] = include_bytes!("../../../assets/splash/trama.jpg");
/// Who painted the picture, as the banner prints it.
const CREDIT: &str = "Kandinsky, 1923";

/// The banner in the person's theme, or `None` when they switched it off. The language is already
/// set. `system_dark` answers for desktops where winit knows no theme.
pub fn banner(ctx: &egui::Context, prefs: &trama_engine::Prefs, system_dark: Option<bool>) -> Option<Splash> {
    if !prefs.loading_banner {
        return None;
    }
    let dark = match prefs.theme.as_str() {
        "dark" => true,
        "light" => false,
        _ => ctx.system_theme().map(|t| t == egui::Theme::Dark).or(system_dark).unwrap_or(false),
    };
    let t = if dark { Tokens::dark() } else { Tokens::light() };
    let colors = Colors::new(t.bg, t.panel, t.text, t.text_secondary, t.accent, t.border_strong);
    let mut splash =
        Splash::new("Trama", env!("CARGO_PKG_VERSION"), colors).with_status(theme::starting_label()).with_backdrop_jpeg(BACKDROP).with_credit(CREDIT);
    let icon = crate::services::app_icon().picture(256);
    if icon.width > 0 {
        splash = splash.with_icon_rgba(icon.rgba, icon.width, icon.height);
    }
    let language = trama_ui_egui::i18n::current().map_or("en", |l| l.code);
    splash = splash.with_home(crate::services::config_dir(), &[crate::services::STATE], language);
    if prefs.loading_banner_stay > 0 {
        splash = splash.with_min_visible(std::time::Duration::from_secs(prefs.loading_banner_stay.min(10)));
    }
    Some(splash)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_banner_shows_until_it_is_switched_off() {
        let ctx = egui::Context::default();
        let mut prefs = trama_engine::Prefs::default();
        assert!(super::banner(&ctx, &prefs, None).is_some());
        prefs.loading_banner = false;
        assert!(super::banner(&ctx, &prefs, None).is_none());
    }
}
