//! Home's carousel of new movies and series from the library.

use crate::api;
use crate::images;
use crate::ui::Ctx;
use crate::ui::cards;
use adw::prelude::*;
use std::rc::Rc;

/// Up to six new movies and series with a backdrop, taking turns between the
/// libraries, unwatched ones first
pub(super) fn featured(latest: &[(api::Item, Vec<api::Item>)]) -> Vec<api::Item> {
    let mut picks: Vec<api::Item> = Vec::new();
    let longest = latest
        .iter()
        .map(|(_, items)| items.len())
        .max()
        .unwrap_or(0);
    for i in 0..longest {
        for (_, items) in latest {
            let Some(item) = items.get(i) else { continue };
            let fits =
                matches!(item.kind.as_str(), "Movie" | "Series") && item.backdrop_image().is_some();
            if fits && !picks.iter().any(|p| p.id == item.id) {
                picks.push(item.clone());
            }
        }
    }
    picks.sort_by_key(|item| item.played());
    picks.truncate(6);
    picks
}

/// Big slides of `items` that move on by themselves, unless the pointer is on them
pub(super) fn carousel(ctx: &Rc<Ctx>, items: &[api::Item]) -> gtk::Widget {
    let slides: Vec<gtk::Widget> = items.iter().map(|item| slide(ctx, item)).collect();
    cards::carousel(&slides)
}

/// "2024  ·  2 h 46 min  ·  Drama, Sci-Fi  ·  ★ 8.1"
fn meta(item: &api::Item) -> Vec<String> {
    let mut meta = Vec::new();
    if let Some(y) = item.production_year {
        meta.push(y.to_string());
    }
    match (item.kind.as_str(), item.child_count, item.runtime_minutes()) {
        ("Series", Some(n), _) => meta.push(format!("{n} season{}", if n == 1 { "" } else { "s" })),
        ("Movie", _, Some(m)) => meta.push(crate::ui::format_runtime(m)),
        _ => {}
    }
    if !item.genres.is_empty() {
        meta.push(
            item.genres
                .iter()
                .take(2)
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    if let Some(score) = item.community_rating {
        meta.push(format!("★ {score:.1}"));
    }
    meta
}

/// A backdrop with the title, a little about it, and Play / More Info
fn slide(ctx: &Rc<Ctx>, item: &api::Item) -> gtk::Widget {
    let info = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .build();
    info.append(&cards::title(ctx, item, "featured-title", 440.0, 140.0));
    if let Some(meta) = cards::slide_meta(&meta(item)) {
        info.append(&meta);
    }
    if let Some(overview) = cards::slide_overview(item.overview.as_deref()) {
        info.append(&overview);
    }
    info.append(&buttons(ctx, item));
    let (overlay, backdrop) = cards::slide_frame(&info);
    if let (Some((id, kind, tag)), Some(client)) = (item.backdrop_image(), ctx.client()) {
        images::set(&backdrop, &client, client.image_url(&id, kind, &tag, 1920));
    }
    cards::attach_item_menu(ctx, &overlay, item);
    overlay.upcast()
}

/// Play (or Resume) and More Info
fn buttons(ctx: &Rc<Ctx>, item: &api::Item) -> gtk::Box {
    let buttons = gtk::Box::builder().spacing(10).margin_top(6).build();
    let play = gtk::Button::builder()
        .css_classes(["pill", "suggested-action"])
        .build();
    let label = if item.resume_seconds() > 0.0 {
        "Resume"
    } else {
        "Play"
    };
    play.set_child(Some(
        &adw::ButtonContent::builder()
            .icon_name("media-playback-start-symbolic")
            .label(label)
            .build(),
    ));
    let (c, i) = (ctx.clone(), item.clone());
    play.connect_clicked(move |_| {
        if i.kind != "Series" {
            crate::ui::play(&c, &i, false);
            return;
        }
        // A series plays its next episode; with none, its page shows
        let (id, c2, i2) = (i.id.clone(), c.clone(), i.clone());
        crate::ui::run(
            &c,
            move |client| client.next_up(Some(&id)),
            move |next| match next.first() {
                Some(episode) => crate::ui::play(&c2, episode, false),
                None => crate::ui::open(&c2, &i2),
            },
        );
    });
    buttons.append(&play);
    let more = gtk::Button::builder()
        .label("More Info")
        .css_classes(["pill"])
        .build();
    let (c, i) = (ctx.clone(), item.clone());
    more.connect_clicked(move |_| crate::ui::open(&c, &i));
    buttons.append(&more);
    buttons
}
