//! A poster card for a movie or show from Seerr, saying what it is to you: a
//! dark ＋ pill to request it (widening to "＋ Request" on hover or focus), or
//! a gold badge once it's yours: "Requested", "Downloading 43%"… And which
//! titles were requested since Jelly started, so that every card and button
//! for one shows it straight away, wherever it is.

use super::dialogs::quick_request;
use super::*;
use crate::seerr::{self, Found};
use crate::ui::Ctx;
use crate::ui::cards::{self, MenuEntries};
use adw::prelude::*;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::{Rc, Weak};

/// Something to update once a title is requested, while it's still there
struct Watcher {
    key: (bool, i64),
    alive: Box<dyn Fn() -> bool>,
    flip: Box<dyn Fn()>,
}

/// The titles requested this session (by `Found::key`), and what shows them
#[derive(Default)]
struct Requests {
    done: HashSet<(bool, i64)>,
    watchers: Vec<Watcher>,
}

impl Requests {
    fn watch(&mut self, watcher: Watcher) {
        // Now and then, let go of those whose widgets are gone
        let count = self.watchers.len();
        if count >= 64 && count.is_power_of_two() {
            self.watchers.retain(|w| (w.alive)());
        }
        self.watchers.push(watcher);
    }

    /// `key` is requested: what to update for it (to run once let go of this)
    fn mark(&mut self, key: (bool, i64)) -> Vec<Box<dyn Fn()>> {
        self.done.insert(key);
        let (theirs, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.watchers)
            .into_iter()
            .filter(|w| (w.alive)())
            .partition(|w| w.key == key);
        self.watchers = rest;
        theirs.into_iter().map(|w| w.flip).collect()
    }
}

thread_local! {
    static REQUESTS: RefCell<Requests> = RefCell::default();
}

/// Whether `key` (`Found::key`) was requested since Jelly started
pub(super) fn was_requested(key: (bool, i64)) -> bool {
    REQUESTS.with(|r| r.borrow().done.contains(&key))
}

/// `key` was just requested: show it on everything showing that title
pub(super) fn mark_requested(key: (bool, i64)) {
    let flips = REQUESTS.with(|r| r.borrow_mut().mark(key));
    for flip in flips {
        flip();
    }
}

/// Run `flip` once `key` is requested, while `widget` is there
pub(super) fn when_requested(
    key: (bool, i64),
    widget: &impl IsA<gtk::Widget>,
    flip: impl Fn() + 'static,
) {
    let weak = widget.as_ref().downgrade();
    REQUESTS.with(|r| {
        r.borrow_mut().watch(Watcher {
            key,
            alive: Box::new(move || weak.upgrade().is_some()),
            flip: Box::new(flip),
        })
    });
}

/// Forget what was requested (signed out of Seerr: it may be someone else next)
pub(super) fn forget_requested() {
    REQUESTS.with(|r| *r.borrow_mut() = Requests::default());
}

/// What a title's gold badge says: how its download's going, or where its
/// request is at. None when it can be requested.
pub(super) fn state_badge(found: &Found) -> Option<String> {
    if was_requested(found.key()) {
        return Some("Requested".into());
    }
    let media = found.media_info.as_ref()?;
    if let Some(fraction) = media.download_progress() {
        return Some(format!("Downloading {:.0}%", fraction * 100.0));
    }
    if let Some(label) = seerr::status_label(media.status) {
        return Some(label.into());
    }
    // Waiting for approval, or approved and not started yet
    let wanted = media.requests.iter().any(|r| matches!(r.status, 1 | 2));
    wanted.then(|| "Requested".into())
}

/// A card's second line: "2016 · Movie · ★ 7.6"; `dated`, when it comes
/// out ("16 Dec 2026 · Movie") rather than the year; `show_kind`, with
/// whether it's a movie or a show
pub(super) fn card_subtitle(found: &Found, show_kind: bool, dated: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    let date = found
        .release_date
        .as_deref()
        .or(found.first_air_date.as_deref())
        .filter(|_| dated)
        .and_then(|d| glib::DateTime::from_iso8601(&format!("{d}T12:00:00Z"), None).ok())
        .and_then(|d| d.format("%-d %b %Y").ok());
    match date {
        Some(date) => parts.push(date.into()),
        None => parts.extend(found.year().map(String::from)),
    }
    if show_kind {
        parts.push(if found.is_show() { "Show" } else { "Movie" }.into());
    }
    if let Some(score) = found.vote_average.filter(|s| *s > 0.0 && !dated) {
        parts.push(format!("★ {score:.1}"));
    }
    parts.join(" · ")
}

fn add_badge(art: &gtk::Overlay, text: &str) {
    art.add_overlay(
        &gtk::Label::builder()
            .label(text)
            .css_classes(["badge"])
            .halign(gtk::Align::End)
            .valign(gtk::Align::Start)
            .build(),
    );
}

/// A Seerr title's poster card, opening its page (which says `reason`, why
/// it was recommended), with a ＋ pill to request it or a gold badge
pub(super) fn requestable_card(
    ctx: &Weak<Ctx>,
    found: Found,
    subtitle: &str,
    reason: Option<String>,
) -> gtk::Widget {
    let (card, art, _) = poster(&found, subtitle);
    // The pill is the card's sibling, not in it: buttons don't go in buttons
    let holder = gtk::Overlay::builder()
        .child(&card)
        .css_classes(["requestable"])
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Start)
        .build();
    let pill = match state_badge(&found) {
        Some(text) => {
            add_badge(&art, &text);
            None
        }
        None => Some(request_pill(ctx, &found, &holder, &art)),
    };
    let (c, f, r) = (ctx.clone(), found.clone(), reason.clone());
    card.connect_clicked(move |_| open_page_with(&c, &f, r.as_deref()));
    let (c, weak_pill) = (ctx.clone(), pill.map(|p| p.downgrade()));
    cards::attach_menu(&holder, move || {
        let mut entries: MenuEntries = Vec::new();
        // The pill's request, while there's one to make
        if let Some(pill) = weak_pill.as_ref().and_then(|p| p.upgrade())
            && pill.parent().is_some()
        {
            entries.push(("Request".into(), Box::new(move || pill.emit_clicked())));
        }
        let (c, f, r) = (c.clone(), found.clone(), reason.clone());
        entries.push((
            "More Info".into(),
            Box::new(move || open_page_with(&c, &f, r.as_deref())),
        ));
        entries
    });
    holder.upcast()
}

/// The ＋ pill on `holder`'s card: it asks to request the title, spinning
/// while Seerr's looked at, and turns into a gold "Requested" on `art` once
/// requested (from here or anywhere else)
fn request_pill(
    ctx: &Weak<Ctx>,
    found: &Found,
    holder: &gtk::Overlay,
    art: &gtk::Overlay,
) -> gtk::Button {
    let icon = gtk::Image::from_icon_name("jelly-add-symbolic");
    let spinner = adw::Spinner::builder()
        .width_request(16)
        .height_request(16)
        .visible(false)
        .build();
    let word = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideRight)
        .transition_duration(200)
        .child(
            &gtk::Label::builder()
                .label("Request")
                .margin_start(4)
                .build(),
        )
        .build();
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    content.append(&icon);
    content.append(&spinner);
    content.append(&word);
    let pill = gtk::Button::builder()
        .child(&content)
        .css_classes(["osd", "request-pill"])
        .halign(gtk::Align::End)
        .valign(gtk::Align::Start)
        .tooltip_text(format!("Request {}", name_year(found)))
        .build();
    holder.add_overlay(&pill);
    widen_on_hover(holder, &word);

    let busy = Rc::new(Cell::new(false));
    let (c, f) = (ctx.clone(), found.clone());
    pill.connect_clicked(move |_| {
        let Some(ctx) = c.upgrade().filter(|_| !busy.get()) else {
            return;
        };
        busy.set(true);
        icon.set_visible(false);
        spinner.set_visible(true);
        let (busy, icon, spinner) = (busy.clone(), icon.clone(), spinner.clone());
        quick_request(
            &ctx,
            &f,
            Rc::new(move |_| {
                busy.set(false);
                spinner.set_visible(false);
                icon.set_visible(true);
            }),
        );
    });
    let (h, a, p) = (holder.downgrade(), art.downgrade(), pill.downgrade());
    when_requested(found.key(), holder, move || {
        if let (Some(holder), Some(art), Some(pill)) = (h.upgrade(), a.upgrade(), p.upgrade()) {
            holder.remove_overlay(&pill);
            add_badge(&art, "Requested");
        }
    });
    pill
}

/// Show `word` while the pointer's on `holder`, or the focus in it
fn widen_on_hover(holder: &gtk::Overlay, word: &gtk::Revealer) {
    let state = Rc::new((Cell::new(false), Cell::new(false)));
    let update = {
        let (state, word) = (state.clone(), word.downgrade());
        move || {
            if let Some(word) = word.upgrade() {
                word.set_reveal_child(state.0.get() || state.1.get());
            }
        }
    };
    let update = Rc::new(update);
    let motion = gtk::EventControllerMotion::new();
    let (s, u) = (state.clone(), update.clone());
    motion.connect_enter(move |_, _, _| {
        s.0.set(true);
        u();
    });
    let (s, u) = (state.clone(), update.clone());
    motion.connect_leave(move |_| {
        s.0.set(false);
        u();
    });
    holder.add_controller(motion);
    let focus = gtk::EventControllerFocus::new();
    let (s, u) = (state.clone(), update.clone());
    focus.connect_enter(move |_| {
        s.1.set(true);
        u();
    });
    focus.connect_leave(move |_| {
        state.1.set(false);
        update();
    });
    holder.add_controller(focus);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watcher(key: (bool, i64), alive: &Rc<Cell<bool>>, flips: &Rc<Cell<u32>>) -> Watcher {
        let (alive, flips) = (alive.clone(), flips.clone());
        Watcher {
            key,
            alive: Box::new(move || alive.get()),
            flip: Box::new(move || flips.set(flips.get() + 1)),
        }
    }

    #[test]
    fn flips_what_shows_a_title_once_it_is_requested() {
        let mut requests = Requests::default();
        let (alive, gone) = (Rc::new(Cell::new(true)), Rc::new(Cell::new(false)));
        let (movie, show, dropped) = (Rc::default(), Rc::default(), Rc::default());
        requests.watch(watcher((false, 7), &alive, &movie));
        requests.watch(watcher((true, 7), &alive, &show));
        requests.watch(watcher((false, 7), &gone, &dropped));
        let flips = requests.mark((false, 7));
        assert_eq!(flips.len(), 1);
        flips.iter().for_each(|f| f());
        assert_eq!((movie.get(), show.get(), dropped.get()), (1, 0, 0));
        // The show with the same TMDB id is still waiting; the rest let go
        assert_eq!(requests.watchers.len(), 1);
        assert!(requests.done.contains(&(false, 7)) && !requests.done.contains(&(true, 7)));
        assert!(requests.mark((false, 7)).is_empty());
    }

    #[test]
    fn remembers_requests_for_this_session() {
        forget_requested();
        assert!(!was_requested((true, 99)));
        mark_requested((true, 99));
        assert!(was_requested((true, 99)) && !was_requested((false, 99)));
        let found = Found {
            id: 99,
            media_type: "tv".into(),
            name: Some("Show".into()),
            ..Default::default()
        };
        assert_eq!(state_badge(&found).as_deref(), Some("Requested"));
        forget_requested();
        assert_eq!(state_badge(&found), None);
    }

    #[test]
    fn formats_card_subtitles() {
        let mut movie = Found {
            media_type: "movie".into(),
            release_date: Some("2016-11-11".into()),
            vote_average: Some(7.64),
            ..Default::default()
        };
        assert_eq!(card_subtitle(&movie, true, false), "2016 · Movie · ★ 7.6");
        assert_eq!(card_subtitle(&movie, false, false), "2016 · ★ 7.6");
        // Coming out: when (in the user's language), not how it's rated yet
        movie.release_date = Some("2026-12-16".into());
        let dated = card_subtitle(&movie, true, true);
        assert!(
            dated.starts_with("16 ") && dated.ends_with(" 2026 · Movie"),
            "{dated}"
        );
        let show = Found {
            media_type: "tv".into(),
            first_air_date: Some("2026-04-01".into()),
            vote_average: Some(0.0),
            ..Default::default()
        };
        assert_eq!(card_subtitle(&show, true, false), "2026 · Show");
        assert_eq!(card_subtitle(&show, false, false), "2026");
    }

    #[test]
    fn badges_what_is_on_its_way() {
        forget_requested();
        let with = |json: &str| Found {
            id: 1,
            media_type: "movie".into(),
            title: Some("Movie".into()),
            media_info: Some(serde_json::from_str(json).unwrap()),
            ..Default::default()
        };
        let downloading = r#"{"status":3,"downloadStatus":[{"size":100,"sizeLeft":57}]}"#;
        assert_eq!(
            state_badge(&with(downloading)).as_deref(),
            Some("Downloading 43%")
        );
        assert_eq!(
            state_badge(&with(r#"{"status":2}"#)).as_deref(),
            Some("Requested")
        );
        let waiting = r#"{"status":1,"requests":[{"status":1}]}"#;
        assert_eq!(state_badge(&with(waiting)).as_deref(), Some("Requested"));
        let declined = r#"{"status":1,"requests":[{"status":3}]}"#;
        assert_eq!(state_badge(&with(declined)), None);
        assert_eq!(state_badge(&Found::default()), None);
    }
}
