//! Discover's carousel: what's trending and isn't in the library yet, big,
//! with ＋ Request and More Info.

use super::card::{was_requested, when_requested};
use super::dialogs::quick_request;
use super::*;
use crate::seerr::Found;
use crate::ui::Ctx;
use crate::ui::cards::{self, MenuEntries};
use adw::prelude::*;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// The carousel of `items`, with `genres` naming their genres
pub(super) fn carousel(
    ctx: &Weak<Ctx>,
    items: &[Found],
    genres: &HashMap<i64, String>,
) -> gtk::Widget {
    let slides: Vec<gtk::Widget> = items.iter().map(|f| slide(ctx, f, genres)).collect();
    cards::carousel(&slides)
}

/// "2024  ·  Movie  ·  Drama, Science Fiction  ·  ★ 8.1"
fn meta(found: &Found, genres: &HashMap<i64, String>) -> Vec<String> {
    let mut meta: Vec<String> = found.year().map(String::from).into_iter().collect();
    meta.push(if found.is_show() { "Show" } else { "Movie" }.into());
    let names: Vec<&str> = found
        .genre_ids
        .iter()
        .filter_map(|id| genres.get(id).map(String::as_str))
        .take(2)
        .collect();
    if !names.is_empty() {
        meta.push(names.join(", "));
    }
    if let Some(score) = found.vote_average.filter(|s| *s > 0.0) {
        meta.push(format!("★ {score:.1}"));
    }
    meta
}

/// A backdrop with the title, a little about it, and ＋ Request / More Info
fn slide(ctx: &Weak<Ctx>, found: &Found, genres: &HashMap<i64, String>) -> gtk::Widget {
    let info = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .build();
    info.append(
        &gtk::Label::builder()
            .label(found.title())
            .xalign(0.0)
            .wrap(true)
            .lines(2)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .css_classes(["featured-title"])
            .build(),
    );
    if let Some(meta) = cards::slide_meta(&meta(found, genres)) {
        info.append(&meta);
    }
    if let Some(overview) = cards::slide_overview(found.overview.as_deref()) {
        info.append(&overview);
    }
    let buttons = gtk::Box::builder().spacing(10).margin_top(6).build();
    let request = request_button(ctx, found);
    buttons.append(&request);
    let more = gtk::Button::builder()
        .label("More Info")
        .css_classes(["pill"])
        .build();
    let (c, f) = (ctx.clone(), found.clone());
    more.connect_clicked(move |_| open_page(&c, &f));
    buttons.append(&more);
    info.append(&buttons);

    let (overlay, backdrop) = cards::slide_frame(&info);
    if let Some(url) = found.backdrop_url() {
        images::set_public(&backdrop, url);
    }
    let (c, f, r) = (ctx.clone(), found.clone(), request.downgrade());
    cards::attach_menu(&overlay, move || {
        let mut entries: MenuEntries = Vec::new();
        if let Some(request) = r.upgrade().filter(|r| r.can_target()) {
            entries.push(("Request".into(), Box::new(move || request.emit_clicked())));
        }
        let (c, f) = (c.clone(), f.clone());
        entries.push(("More Info".into(), Box::new(move || open_page(&c, &f))));
        entries
    });
    overlay.upcast()
}

/// ＋ Request, spinning while Seerr's looked at, and "Requested" once it is
/// (from here or anywhere else), without the page moving
fn request_button(ctx: &Weak<Ctx>, found: &Found) -> gtk::Button {
    let icon = gtk::Image::from_icon_name("jelly-add-symbolic");
    let spinner = adw::Spinner::builder()
        .width_request(16)
        .height_request(16)
        .visible(false)
        .build();
    let label = gtk::Label::new(Some("Request"));
    let content = gtk::Box::builder().spacing(8).build();
    content.append(&icon);
    content.append(&spinner);
    content.append(&label);
    let button = gtk::Button::builder()
        .child(&content)
        .css_classes(["pill", "suggested-action"])
        .build();
    if was_requested(found.key()) {
        show_requested(&button, &icon, &label);
        return button;
    }
    let busy = Rc::new(Cell::new(false));
    let (c, f, i, s) = (ctx.clone(), found.clone(), icon.clone(), spinner.clone());
    button.connect_clicked(move |_| {
        let Some(ctx) = c.upgrade().filter(|_| !busy.get()) else {
            return;
        };
        busy.set(true);
        i.set_visible(false);
        s.set_visible(true);
        let (busy, i, s) = (busy.clone(), i.clone(), s.clone());
        quick_request(
            &ctx,
            &f,
            Rc::new(move |_| {
                busy.set(false);
                s.set_visible(false);
                i.set_visible(true);
            }),
        );
    });
    let (b, i, l) = (button.downgrade(), icon.downgrade(), label.downgrade());
    when_requested(found.key(), &button, move || {
        if let (Some(button), Some(icon), Some(label)) = (b.upgrade(), i.upgrade(), l.upgrade()) {
            show_requested(&button, &icon, &label);
        }
    });
    button
}

/// A ✓ Requested that does nothing more
fn show_requested(button: &gtk::Button, icon: &gtk::Image, label: &gtk::Label) {
    icon.set_icon_name(Some("object-select-symbolic"));
    label.set_label("Requested");
    button.remove_css_class("suggested-action");
    button.add_css_class("requested");
    button.set_can_target(false);
    button.set_focusable(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_a_slide_is() {
        let genres = HashMap::from([(18, "Drama".to_string()), (878, "Science Fiction".into())]);
        let found = Found {
            media_type: "movie".into(),
            release_date: Some("2026-12-16".into()),
            genre_ids: vec![878, 12, 18, 28],
            vote_average: Some(7.84),
            ..Default::default()
        };
        assert_eq!(
            meta(&found, &genres),
            ["2026", "Movie", "Science Fiction, Drama", "★ 7.8"]
        );
        let show = Found {
            media_type: "tv".into(),
            ..Default::default()
        };
        assert_eq!(meta(&show, &genres), ["Show"]);
    }
}
