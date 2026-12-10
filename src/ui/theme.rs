//! Appearance: built-in color palettes, dark/light/system color scheme, and an
//! optional user stylesheet at ~/.config/mote/style.css (or
//! %LOCALAPPDATA%\mote\style.css on Windows).

use crate::session::{self, Appearance, ColorScheme, Theme};
use crate::ui::Ctx;
use adw::prelude::*;
use gtk::{gdk, gio};
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const USER_CSS_TEMPLATE: &str = "\
/* Custom CSS for Mote — overrides the built-in theme.
 * Edit this file, then click Reload in Appearance (Ctrl+,) or restart Mote.
 *
 * Useful variables:
 *   --accent-bg-color      buttons, badges, seek bar & progress fill
 *   --accent-fg-color      text/icons on accent surfaces
 *   --accent-color         hovered titles and accent text
 *   --window-bg-color      window background
 *   --view-bg-color        content view background
 *   --headerbar-bg-color   header bar background
 *   --popover-bg-color     menus and popovers
 *   --dialog-bg-color      dialogs
 *   --thumbnail-bg-color   card placeholder background
 */

/* Example:
:root {
  --accent-bg-color: #6ea8ff;
  --accent-fg-color: #0b1628;
  --accent-color: #96c2ff;
}
*/
";

struct State {
    palette: gtk::CssProvider,
    user: gtk::CssProvider,
    theme: Cell<Theme>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Path to the user's optional custom stylesheet
pub fn custom_css_path() -> PathBuf {
    session::config_dir().join("style.css")
}

/// Set up the base stylesheet, active theme palette, and optional user CSS.
/// Call once on application startup.
pub fn init() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let base = gtk::CssProvider::new();
    base.load_from_string(include_str!("../style.css"));
    gtk::style_context_add_provider_for_display(
        &display,
        &base,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    let palette = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(
        &display,
        &palette,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
    );

    let user = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(&display, &user, gtk::STYLE_PROVIDER_PRIORITY_USER);

    let appearance = session::settings().appearance;
    let state = State {
        palette,
        user,
        theme: Cell::new(appearance.theme),
    };
    STATE.with(|s| *s.borrow_mut() = Some(state));

    apply(&appearance);
    let _ = reload_custom();

    let style = adw::StyleManager::default();
    style.connect_dark_notify(|style| {
        refresh_palette(style.is_dark());
    });
}

/// Apply `appearance` immediately to the running window
pub fn apply(appearance: &Appearance) {
    let style = adw::StyleManager::default();
    style.set_color_scheme(match appearance.scheme {
        ColorScheme::Dark => adw::ColorScheme::ForceDark,
        ColorScheme::Light => adw::ColorScheme::ForceLight,
        ColorScheme::System => adw::ColorScheme::Default,
    });
    STATE.with(|s| {
        if let Some(state) = s.borrow().as_ref() {
            state.theme.set(appearance.theme);
        }
    });
    refresh_palette(style.is_dark());
}

fn refresh_palette(dark: bool) {
    STATE.with(|s| {
        if let Some(state) = s.borrow().as_ref() {
            state
                .palette
                .load_from_string(palette_css(state.theme.get(), dark));
        }
    });
}

/// Re-read the user's custom stylesheet if present; clears overrides if absent.
/// Returns `Ok(true)` when a stylesheet was loaded, `Ok(false)` when none exists.
pub fn reload_custom() -> Result<bool, String> {
    let path = custom_css_path();
    let (loaded, css) = match fs::read_to_string(&path) {
        Ok(text) => (true, text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (false, String::new()),
        Err(e) => return Err(e.to_string()),
    };
    STATE.with(|s| {
        if let Some(state) = s.borrow().as_ref() {
            state.user.load_from_string(&css);
        }
    });
    Ok(loaded)
}

/// Ensure a starter `style.css` exists, then open it in the user's editor
fn open_custom_css(ctx: &Rc<Ctx>) {
    let path = custom_css_path();
    if !path.exists() {
        if let Some(dir) = path.parent()
            && let Err(e) = fs::create_dir_all(dir)
        {
            ctx.toast(&format!("Couldn't create config folder: {e}"));
            return;
        }
        if let Err(e) = fs::write(&path, USER_CSS_TEMPLATE) {
            ctx.toast(&format!("Couldn't create style.css: {e}"));
            return;
        }
    }
    let file = gio::File::for_path(&path);
    gtk::FileLauncher::new(Some(&file)).launch(Some(&ctx.window), gio::Cancellable::NONE, |_| {});
}

/// Show the Appearance preferences dialog
pub fn show(ctx: &Rc<Ctx>) {
    let dialog = adw::PreferencesDialog::builder()
        .title("Appearance")
        .content_width(460)
        .build();
    let page = adw::PreferencesPage::new();

    let style_group = adw::PreferencesGroup::builder().title("Style").build();
    style_group.add(&scheme_row());
    style_group.add(&theme_row());
    page.add(&style_group);

    let css_group = adw::PreferencesGroup::builder()
        .title("Custom CSS")
        .description("Override any variable or widget style for Mote without changing other apps.")
        .build();
    css_group.add(&custom_css_row(ctx));
    page.add(&css_group);

    dialog.add(&page);
    dialog.present(Some(&ctx.window));
}

fn save_appearance(update: impl FnOnce(&mut Appearance)) {
    let mut settings = session::settings();
    update(&mut settings.appearance);
    apply(&settings.appearance);
    session::save_settings(&settings);
}

fn scheme_row() -> adw::ActionRow {
    let current = session::settings().appearance.scheme;
    let row = adw::ActionRow::builder().title("Color Scheme").build();
    let group_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .valign(gtk::Align::Center)
        .css_classes(["linked"])
        .build();
    let mut first: Option<gtk::ToggleButton> = None;
    for (scheme, label) in [
        (ColorScheme::Dark, "Dark"),
        (ColorScheme::Light, "Light"),
        (ColorScheme::System, "System"),
    ] {
        let button = gtk::ToggleButton::builder()
            .label(label)
            .active(scheme == current)
            .build();
        if let Some(ref f) = first {
            button.set_group(Some(f));
        } else {
            first = Some(button.clone());
        }
        button.connect_toggled(move |b| {
            if b.is_active() {
                save_appearance(|a| a.scheme = scheme);
            }
        });
        group_box.append(&button);
    }
    row.add_suffix(&group_box);
    row
}

fn theme_row() -> adw::ActionRow {
    let current = session::settings().appearance.theme;
    let row = adw::ActionRow::builder()
        .title("Theme")
        .subtitle(theme_label(current))
        .build();
    let swatches = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .valign(gtk::Align::Center)
        .build();
    let mut first: Option<gtk::ToggleButton> = None;
    for (theme, class) in [
        (Theme::Mote, "theme-swatch-mote"),
        (Theme::System, "theme-swatch-system"),
        (Theme::Gold, "theme-swatch-gold"),
        (Theme::Cobalt, "theme-swatch-cobalt"),
        (Theme::Ember, "theme-swatch-ember"),
        (Theme::Sage, "theme-swatch-sage"),
    ] {
        let label = theme_label(theme);
        let button = gtk::ToggleButton::builder()
            .tooltip_text(label)
            .active(theme == current)
            .css_classes(["theme-swatch", class])
            .build();
        button.update_property(&[gtk::accessible::Property::Label(label)]);
        if let Some(ref f) = first {
            button.set_group(Some(f));
        } else {
            first = Some(button.clone());
        }
        let r = row.clone();
        button.connect_toggled(move |b| {
            if b.is_active() {
                r.set_subtitle(label);
                save_appearance(|a| a.theme = theme);
            }
        });
        swatches.append(&button);
    }
    row.add_suffix(&swatches);
    row
}

fn custom_css_row(ctx: &Rc<Ctx>) -> adw::ActionRow {
    let subtitle = from_home(&custom_css_path(), &gtk::glib::home_dir());
    let row = adw::ActionRow::builder()
        .title("User Stylesheet")
        .subtitle(subtitle)
        .subtitle_lines(1)
        .build();
    let actions = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(6)
        .valign(gtk::Align::Center)
        .build();
    let edit = gtk::Button::builder().label("Edit").build();
    let weak = Rc::downgrade(ctx);
    edit.connect_clicked(move |_| {
        if let Some(ctx) = weak.upgrade() {
            open_custom_css(&ctx);
        }
    });
    let reload = gtk::Button::builder()
        .icon_name("view-refresh-symbolic")
        .tooltip_text("Reload style.css")
        .build();
    let weak = Rc::downgrade(ctx);
    reload.connect_clicked(move |_| {
        let Some(ctx) = weak.upgrade() else { return };
        match reload_custom() {
            Ok(true) => ctx.toast("Reloaded custom CSS"),
            Ok(false) => ctx.toast("No custom style.css found"),
            Err(e) => ctx.toast(&format!("Couldn't read style.css: {e}")),
        }
    });
    actions.append(&edit);
    actions.append(&reload);
    row.add_suffix(&actions);
    row
}

/// A path as people write it: ~/.config/mote/style.css (on Unix)
fn from_home(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if cfg!(unix) && !home.as_os_str().is_empty() => {
            format!("~/{}", rest.display())
        }
        _ => path.display().to_string(),
    }
}

fn theme_label(theme: Theme) -> &'static str {
    match theme {
        Theme::Mote => "Mote",
        Theme::System => "System",
        Theme::Gold => "Gold",
        Theme::Cobalt => "Cobalt",
        Theme::Ember => "Ember",
        Theme::Sage => "Sage",
    }
}

/// Palette CSS variables for `theme` in `dark` or light mode.
/// `Theme::System` returns empty CSS so libadwaita follows the desktop.
pub fn palette_css(theme: Theme, dark: bool) -> &'static str {
    match (theme, dark) {
        (Theme::System, _) => "",
        (Theme::Mote, false) => {
            ":root {\n\
              --accent-bg-color: #242733;\n\
              --accent-fg-color: #ffffff;\n\
              --accent-color: #181b24;\n\
            }"
        }
        (Theme::Mote, true) => {
            ":root {\n\
              --accent-bg-color: #eef0f5;\n\
              --accent-fg-color: #111319;\n\
              --accent-color: #ffffff;\n\
              --window-bg-color: #111319;\n\
              --view-bg-color: #111319;\n\
              --headerbar-bg-color: #111319;\n\
              --headerbar-backdrop-color: #111319;\n\
              --popover-bg-color: #1d202b;\n\
              --dialog-bg-color: #1d202b;\n\
              --thumbnail-bg-color: #242733;\n\
            }"
        }
        (Theme::Gold, false) => {
            ":root {\n\
              --accent-bg-color: #d4890f;\n\
              --accent-fg-color: #ffffff;\n\
              --accent-color: #9e6100;\n\
            }"
        }
        (Theme::Gold, true) => {
            ":root {\n\
              --accent-bg-color: #f0a92b;\n\
              --accent-fg-color: rgb(0 0 0 / 85%);\n\
              --accent-color: #ffd06b;\n\
              --window-bg-color: #15111c;\n\
              --view-bg-color: #15111c;\n\
              --headerbar-bg-color: #15111c;\n\
              --headerbar-backdrop-color: #15111c;\n\
              --popover-bg-color: #262030;\n\
              --dialog-bg-color: #262030;\n\
              --thumbnail-bg-color: #2b2236;\n\
            }"
        }
        (Theme::Cobalt, false) => {
            ":root {\n\
              --accent-bg-color: #2d66c8;\n\
              --accent-fg-color: #ffffff;\n\
              --accent-color: #1d4fa8;\n\
            }"
        }
        (Theme::Cobalt, true) => {
            ":root {\n\
              --accent-bg-color: #6ea8ff;\n\
              --accent-fg-color: #0b1628;\n\
              --accent-color: #96c2ff;\n\
              --window-bg-color: #0f131c;\n\
              --view-bg-color: #0f131c;\n\
              --headerbar-bg-color: #0f131c;\n\
              --headerbar-backdrop-color: #0f131c;\n\
              --popover-bg-color: #1a2130;\n\
              --dialog-bg-color: #1a2130;\n\
              --thumbnail-bg-color: #222b3e;\n\
            }"
        }
        (Theme::Ember, false) => {
            ":root {\n\
              --accent-bg-color: #c9453b;\n\
              --accent-fg-color: #ffffff;\n\
              --accent-color: #a83229;\n\
            }"
        }
        (Theme::Ember, true) => {
            ":root {\n\
              --accent-bg-color: #f06a5c;\n\
              --accent-fg-color: #1d0c0a;\n\
              --accent-color: #ff8e82;\n\
              --window-bg-color: #181214;\n\
              --view-bg-color: #181214;\n\
              --headerbar-bg-color: #181214;\n\
              --headerbar-backdrop-color: #181214;\n\
              --popover-bg-color: #271d20;\n\
              --dialog-bg-color: #271d20;\n\
              --thumbnail-bg-color: #322428;\n\
            }"
        }
        (Theme::Sage, false) => {
            ":root {\n\
              --accent-bg-color: #2e7d5b;\n\
              --accent-fg-color: #ffffff;\n\
              --accent-color: #1f6145;\n\
            }"
        }
        (Theme::Sage, true) => {
            ":root {\n\
              --accent-bg-color: #6bc49c;\n\
              --accent-fg-color: #0c1f16;\n\
              --accent-color: #8fd9b7;\n\
              --window-bg-color: #101714;\n\
              --view-bg-color: #101714;\n\
              --headerbar-bg-color: #101714;\n\
              --headerbar-backdrop-color: #101714;\n\
              --popover-bg-color: #1b2621;\n\
              --dialog-bg-color: #1b2621;\n\
              --thumbnail-bg-color: #22302a;\n\
            }"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn paths_in_the_home_folder_start_with_a_tilde() {
        let home = Path::new("/home/you");
        assert_eq!(
            from_home(Path::new("/home/you/.config/mote/style.css"), home),
            "~/.config/mote/style.css"
        );
        assert_eq!(
            from_home(Path::new("/etc/mote/style.css"), home),
            "/etc/mote/style.css"
        );
    }

    #[test]
    fn system_theme_leaves_libadwaita_untouched() {
        assert!(palette_css(Theme::System, false).is_empty());
        assert!(palette_css(Theme::System, true).is_empty());
    }

    #[test]
    fn built_in_palettes_set_accent_and_dark_surfaces() {
        for theme in [
            Theme::Mote,
            Theme::Gold,
            Theme::Cobalt,
            Theme::Ember,
            Theme::Sage,
        ] {
            let light = palette_css(theme, false);
            let dark = palette_css(theme, true);
            for css in [light, dark] {
                assert!(css.contains("--accent-bg-color:"), "{theme:?}");
                assert!(css.contains("--accent-fg-color:"), "{theme:?}");
                assert!(css.contains("--accent-color:"), "{theme:?}");
            }
            assert!(dark.contains("--window-bg-color:"), "{theme:?}");
            assert!(!light.contains("--window-bg-color:"), "{theme:?}");
        }
    }
}
