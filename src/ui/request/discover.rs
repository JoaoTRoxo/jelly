//! Discover, Home's second tab: movies and shows that aren't in the library
//! yet, from Seerr. A carousel of what's trending; the All / Movies / Shows
//! filter, with genres to browse; and shelves of picks from what's been
//! watched, Trending, Popular, and Coming Soon. What it shows is kept for half
//! an hour, so going back and forth between the tabs is instant and keeps
//! where it's scrolled to.

use super::card::{card_subtitle, requestable_card};
use super::recommend::{self, Discovered, Filter};
use super::*;
use crate::seerr::{self, Genre};
use crate::ui::Ctx;
use crate::ui::cards::{self, Shape};
use adw::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

/// How long what Discover shows is kept before it's fetched again
const KEEP_FOR: Duration = Duration::from_secs(30 * 60);

/// Which Seerr, and whether signed in to it: what Discover shows
#[derive(Debug, Clone, PartialEq)]
struct Account {
    url: String,
    signed_in: bool,
}

impl Account {
    /// Seerr's, when there's one: signed in, or its address known
    fn now() -> Option<Account> {
        match session::load_seerr() {
            Some(s) => Some(Account {
                url: s.url,
                signed_in: true,
            }),
            None => {
                let url = session::settings().seerr_url;
                (!url.is_empty()).then_some(Account {
                    url,
                    signed_in: false,
                })
            }
        }
    }
}

pub struct Discover {
    ctx: Weak<Ctx>,
    /// "content" (scrolling, with empty shelves while loading), "signed-out"
    /// or "error"
    pub root: gtk::Stack,
    pub scroller: gtk::ScrolledWindow,
    content: gtk::Box,
    hero: gtk::Box,
    filter_bar: gtk::Box,
    genres: gtk::Box,
    genre_pills: gtk::FlowBox,
    shelves: gtk::Box,
    filter: Cell<Filter>,
    data: RefCell<Option<Rc<Discovered>>>,
    loaded_at: Cell<Option<Instant>>,
    loading: Cell<bool>,
    /// Bumped by each load, so answers to older ones are dropped
    generation: Cell<u64>,
    /// The sign-in ended while loading
    expired: Cell<bool>,
    account: RefCell<Option<Account>>,
    has_hero: Cell<bool>,
    on_layout: RefCell<Option<Box<dyn Fn()>>>,
}

impl Discover {
    pub fn new(ctx: &Rc<Ctx>) -> Rc<Discover> {
        let hero = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let (filter_bar, toggles) = filter_bar();
        let genre_pills = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .row_spacing(8)
            .column_spacing(8)
            .max_children_per_line(30)
            .margin_start(30)
            .margin_end(30)
            .build();
        let genres = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(12)
            .visible(false)
            .build();
        genres.append(
            &gtk::Label::builder()
                .label("Browse by Genre")
                .xalign(0.0)
                .css_classes(["shelf-title", "shelf-heading"])
                .build(),
        );
        genres.append(&genre_pills);
        let shelves = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(26)
            .build();
        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(26)
            .margin_bottom(32)
            .build();
        for part in [
            hero.upcast_ref::<gtk::Widget>(),
            filter_bar.upcast_ref(),
            genres.upcast_ref(),
            shelves.upcast_ref(),
        ] {
            content.append(part);
        }
        let scroller = gtk::ScrolledWindow::builder()
            .child(&content)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .build();
        let root = gtk::Stack::new();
        root.add_named(&scroller, Some("content"));
        let this = Rc::new(Discover {
            ctx: Rc::downgrade(ctx),
            root,
            scroller,
            content,
            hero,
            filter_bar,
            genres,
            genre_pills,
            shelves,
            filter: Cell::new(Filter::All),
            data: RefCell::default(),
            loaded_at: Cell::new(None),
            loading: Cell::new(false),
            generation: Cell::new(0),
            expired: Cell::new(false),
            account: RefCell::new(Account::now()),
            has_hero: Cell::new(false),
            on_layout: RefCell::default(),
        });
        for (toggle, filter) in toggles {
            let weak = Rc::downgrade(&this);
            toggle.connect_toggled(move |toggle| {
                if let Some(this) = weak.upgrade().filter(|_| toggle.is_active()) {
                    this.filter.set(filter);
                    this.fill();
                }
            });
        }
        let weak = Rc::downgrade(&this);
        this.scroller.vadjustment().connect_value_changed(move |_| {
            if let Some(this) = weak.upgrade() {
                this.layout_changed();
            }
        });
        this
    }

    /// Whether there's a Seerr to discover with: signed in, or its address known
    pub fn available() -> bool {
        Account::now().is_some()
    }

    /// Whether a carousel's at the top, under the header bar
    pub fn has_hero(&self) -> bool {
        self.has_hero.get() && self.root.visible_child_name().as_deref() == Some("content")
    }

    /// Whether anything's scrolled under the header bar
    pub fn scrolled(&self) -> bool {
        self.root.visible_child_name().as_deref() == Some("content")
            && self.scroller.vadjustment().value() > 0.0
    }

    /// Call `f` when `has_hero` or `scrolled` may have changed
    pub fn connect_layout(&self, f: impl Fn() + 'static) {
        *self.on_layout.borrow_mut() = Some(Box::new(f));
    }

    fn layout_changed(&self) {
        if let Some(f) = self.on_layout.borrow().as_ref() {
            f();
        }
    }

    fn set_hero(&self, has_hero: bool) {
        self.has_hero.set(has_hero);
        self.content.set_margin_top(if has_hero { 0 } else { 12 });
        self.layout_changed();
    }

    fn show_child(&self, name: &str) {
        self.root.set_visible_child_name(name);
        self.layout_changed();
    }

    /// Start over if Seerr's account changed (signed in or out, another Seerr)
    pub fn sync(&self) {
        let now = Account::now();
        if *self.account.borrow() != now {
            *self.account.borrow_mut() = now;
            self.reset();
        }
    }

    fn reset(&self) {
        self.generation.set(self.generation.get() + 1);
        self.loading.set(false);
        *self.data.borrow_mut() = None;
        self.loaded_at.set(None);
        crate::ui::clear(&self.hero);
        crate::ui::clear(&self.shelves);
        self.scroller.vadjustment().set_value(0.0);
        self.set_hero(false);
    }

    /// On screen: show what there is, fetching it again when `force`d or
    /// once it's older than `KEEP_FOR`
    pub fn show(self: &Rc<Self>, force: bool) {
        self.sync();
        let signed_in = self.account.borrow().as_ref().map(|a| a.signed_in);
        match signed_in {
            None => {}
            Some(false) => self.show_signed_out(),
            Some(true) => {
                let stale = self
                    .loaded_at
                    .get()
                    .is_none_or(|at| at.elapsed() > KEEP_FOR);
                if force || (stale && !self.loading.get()) {
                    self.load();
                }
            }
        }
    }

    /// Fetch it in the background, if it isn't yet, to show it straight away
    pub fn warm(self: &Rc<Self>) {
        self.sync();
        let signed_in = self.account.borrow().as_ref().is_some_and(|a| a.signed_in);
        if signed_in && self.data.borrow().is_none() && !self.loading.get() {
            self.load();
        }
    }

    fn load(self: &Rc<Self>) {
        let Some(seerr) = client() else {
            self.show_signed_out();
            return;
        };
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        self.loading.set(true);
        if self.data.borrow().is_none() {
            self.show_skeleton();
        }
        let jellyfin = self.ctx.upgrade().and_then(|c| c.client());
        let this = Rc::downgrade(self);
        run(
            seerr,
            move |seerr| recommend::fetch(seerr, jellyfin.as_ref()),
            move |result| {
                let Some(this) = this.upgrade() else { return };
                if this.generation.get() != generation {
                    return; // started over since
                }
                this.loading.set(false);
                match result {
                    Ok(data) => this.show_data(data),
                    Err(seerr::Error::SignIn) => {
                        session::clear_seerr();
                        this.expired.set(true);
                        *this.account.borrow_mut() = Account::now();
                        this.reset();
                        this.show_signed_out();
                    }
                    // Keep showing what's there
                    Err(e) if this.data.borrow().is_some() => {
                        if let Some(ctx) = this.ctx.upgrade() {
                            ctx.toast(&e.to_string());
                        }
                    }
                    Err(e) => this.show_error(&e.to_string()),
                }
            },
        );
    }

    /// Shelves of empty cards, while it loads
    fn show_skeleton(&self) {
        crate::ui::clear(&self.hero);
        crate::ui::clear(&self.shelves);
        self.filter_bar.set_visible(false);
        self.genres.set_visible(false);
        for title in ["Trending", "Popular Movies", "Popular Shows"] {
            self.shelves
                .append(&cards::skeleton_shelf(title, Shape::Poster, 10));
        }
        self.set_hero(false);
        self.show_child("content");
    }

    fn show_data(self: &Rc<Self>, data: Discovered) {
        self.expired.set(false);
        let data = Rc::new(data);
        *self.data.borrow_mut() = Some(data.clone());
        self.loaded_at.set(Some(Instant::now()));
        crate::ui::clear(&self.hero);
        let items = recommend::hero(&data);
        if !items.is_empty() {
            self.hero
                .append(&hero::carousel(&self.ctx, &items, &genre_names(&data)));
        }
        self.filter_bar.set_visible(true);
        self.set_hero(!items.is_empty());
        self.fill();
        self.show_child("content");
    }

    /// The shelves and genres for the filter
    fn fill(self: &Rc<Self>) {
        let Some(data) = self.data.borrow().clone() else {
            return;
        };
        crate::ui::clear(&self.shelves);
        for shelf in recommend::shelves(&data, self.filter.get()) {
            let cards: Vec<gtk::Widget> = shelf
                .picks
                .into_iter()
                .map(|pick| {
                    let subtitle = card_subtitle(&pick.found, shelf.show_kind, shelf.dated);
                    requestable_card(&self.ctx, pick.found, &subtitle, pick.reason)
                })
                .collect();
            self.shelves
                .append(&cards::shelf(&shelf.title, cards, None));
        }
        if self.shelves.first_child().is_none() {
            self.shelves.append(
                &gtk::Label::builder()
                    .label("Nothing new to discover here right now")
                    .xalign(0.0)
                    .margin_start(30)
                    .css_classes(["dim-label"])
                    .build(),
            );
        }
        self.fill_genres(&data);
    }

    fn fill_genres(&self, data: &Discovered) {
        let (kind, genres) = match self.filter.get() {
            Filter::All => {
                self.genres.set_visible(false);
                return;
            }
            Filter::Movies => ("movie", &data.movie_genres),
            Filter::Shows => ("tv", &data.tv_genres),
        };
        self.genre_pills.remove_all();
        for genre in genres {
            let button = gtk::Button::builder()
                .label(genre.name.as_str())
                .css_classes(["genre-pill"])
                .build();
            let (c, g) = (self.ctx.clone(), genre.clone());
            button.connect_clicked(move |_| open_genre(&c, kind, &g));
            self.genre_pills.append(&button);
            // The button takes the focus, not the box around it
            if let Some(child) = button.parent() {
                child.set_focusable(false);
            }
        }
        self.genres.set_visible(!genres.is_empty());
    }

    fn show_signed_out(self: &Rc<Self>) {
        if let Some(old) = self.root.child_by_name("signed-out") {
            self.root.remove(&old);
        }
        let (title, description) = if self.expired.get() {
            (
                "Your Seerr sign-in ended",
                "Sign in to Seerr again to find movies and shows that aren't in your library yet, and request them.",
            )
        } else {
            (
                "Find Something New",
                "Find movies and shows that aren't in your library yet, and request them through Seerr.",
            )
        };
        let button = gtk::Button::builder()
            .label("Sign In to Seerr")
            .css_classes(["pill", "suggested-action"])
            .halign(gtk::Align::Center)
            .build();
        let c = self.ctx.clone();
        button.connect_clicked(move |_| {
            let Some(ctx) = c.upgrade() else { return };
            // Home and Discover both change: On the Way, and this
            let w = Rc::downgrade(&ctx);
            sign_in(
                &ctx,
                None,
                None,
                Rc::new(move || {
                    if let Some(ctx) = w.upgrade() {
                        ctx.refresh_visible();
                    }
                }),
            );
        });
        let status = adw::StatusPage::builder()
            .icon_name("jelly-discover-symbolic")
            .title(title)
            .description(description)
            .child(&button)
            .vexpand(true)
            .build();
        self.root.add_named(&status, Some("signed-out"));
        self.set_hero(false);
        self.show_child("signed-out");
    }

    fn show_error(self: &Rc<Self>, message: &str) {
        if let Some(old) = self.root.child_by_name("error") {
            self.root.remove(&old);
        }
        let weak = Rc::downgrade(self);
        let page = crate::ui::error_page(message, move || {
            if let Some(this) = weak.upgrade() {
                this.show(true);
            }
        });
        self.root.add_named(&page, Some("error"));
        self.set_hero(false);
        self.show_child("error");
    }
}

/// All | Movies | Shows, as linked toggle buttons, and what each shows
fn filter_bar() -> (gtk::Box, [(gtk::ToggleButton, Filter); 3]) {
    let bar = gtk::Box::builder()
        .css_classes(["linked", "discover-filter"])
        .halign(gtk::Align::Start)
        .margin_start(30)
        .margin_end(30)
        .visible(false)
        .build();
    let all = gtk::ToggleButton::builder()
        .label("All")
        .active(true)
        .build();
    let movies = gtk::ToggleButton::builder()
        .label("Movies")
        .group(&all)
        .build();
    let shows = gtk::ToggleButton::builder()
        .label("Shows")
        .group(&all)
        .build();
    for toggle in [&all, &movies, &shows] {
        bar.append(toggle);
    }
    (
        bar,
        [
            (all, Filter::All),
            (movies, Filter::Movies),
            (shows, Filter::Shows),
        ],
    )
}

/// Each genre's name, by its id
fn genre_names(data: &Discovered) -> HashMap<i64, String> {
    data.movie_genres
        .iter()
        .chain(&data.tv_genres)
        .map(|g| (g.id, g.name.clone()))
        .collect()
}

fn open_genre(ctx: &Weak<Ctx>, kind: &'static str, genre: &Genre) {
    if let Some(ctx) = ctx.upgrade() {
        ctx.nav.push(&genre::page(&ctx, kind, genre));
    }
}
