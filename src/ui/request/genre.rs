//! A genre's movies or shows that aren't in the library yet, from Seerr: a
//! grid of them that loads more as it's scrolled down.

use super::card::{card_subtitle, requestable_card};
use super::*;
use crate::seerr::{self, Genre};
use crate::ui::Ctx;
use adw::prelude::*;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::{Rc, Weak};

/// About how many titles each load adds
const BATCH: usize = 20;
/// How near the bottom (in pixels) scrolling loads more
const NEAR_BOTTOM: f64 = 800.0;

struct GenrePage {
    ctx: Weak<Ctx>,
    kind: &'static str,
    genre_id: i64,
    stack: gtk::Stack,
    scroller: gtk::ScrolledWindow,
    grid: gtk::FlowBox,
    spinner: adw::Spinner,
    more: gtk::Button,
    /// The page of Seerr's list to go on from, if there's more
    next_page: Cell<Option<u32>>,
    loading: Cell<bool>,
    /// Loading more didn't work: only the button tries again
    failed: Cell<bool>,
    seen: RefCell<HashSet<(bool, i64)>>,
}

/// The movies (`kind` movie) or shows (tv) of `genre` to request
pub fn page(ctx: &Rc<Ctx>, kind: &'static str, genre: &Genre) -> adw::NavigationPage {
    let grid = crate::ui::library::grid();
    let spinner = adw::Spinner::builder()
        .width_request(32)
        .height_request(32)
        .halign(gtk::Align::Center)
        .visible(false)
        .build();
    let more = gtk::Button::builder()
        .label("Load More")
        .css_classes(["pill"])
        .halign(gtk::Align::Center)
        .visible(false)
        .build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(18)
        .margin_top(12)
        .margin_bottom(32)
        .margin_start(24)
        .margin_end(24)
        .build();
    content.append(&grid);
    content.append(&spinner);
    content.append(&more);
    let scroller = gtk::ScrolledWindow::builder()
        .child(&content)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    let stack = gtk::Stack::new();
    stack.add_named(&crate::ui::loading(), Some("loading"));
    stack.add_named(&scroller, Some("content"));
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());
    toolbar.set_content(Some(&stack));
    let kind_name = if kind == "tv" { "Shows" } else { "Movies" };
    let page = adw::NavigationPage::builder()
        .title(format!("{} {kind_name}", genre.name))
        .child(&toolbar)
        .build();

    let this = Rc::new(GenrePage {
        ctx: Rc::downgrade(ctx),
        kind: if kind == "tv" { "tv" } else { "movie" },
        genre_id: genre.id,
        stack,
        scroller,
        grid,
        spinner,
        more,
        next_page: Cell::new(Some(1)),
        loading: Cell::new(false),
        failed: Cell::new(false),
        seen: RefCell::default(),
    });
    let adjustment = this.scroller.vadjustment();
    let weak = Rc::downgrade(&this);
    adjustment.connect_value_changed(move |_| {
        if let Some(this) = weak.upgrade() {
            this.maybe_more();
        }
    });
    // Grown (or the window has): maybe it doesn't fill the window yet
    let weak = Rc::downgrade(&this);
    adjustment.connect_changed(move |_| {
        if let Some(this) = weak.upgrade() {
            this.maybe_more();
        }
    });
    let weak = Rc::downgrade(&this);
    this.more.connect_clicked(move |_| {
        if let Some(this) = weak.upgrade() {
            this.failed.set(false);
            this.load_more();
        }
    });
    this.load_more();
    // The page keeps it while it's there
    page.connect_shown(move |_| this.maybe_more());
    page
}

impl GenrePage {
    /// Load more when scrolled near the bottom
    fn maybe_more(self: &Rc<Self>) {
        let a = self.scroller.vadjustment();
        if a.value() + a.page_size() >= a.upper() - NEAR_BOTTOM {
            self.load_more();
        }
    }

    fn load_more(self: &Rc<Self>) {
        if self.loading.get() || self.failed.get() {
            return;
        }
        let Some(page) = self.next_page.get() else {
            return;
        };
        let Some(client) = client() else {
            self.show_problem(seerr::Error::SignIn);
            return;
        };
        self.loading.set(true);
        self.more.set_visible(false);
        self.spinner.set_visible(!self.seen.borrow().is_empty());
        let (this, kind, id) = (Rc::downgrade(self), self.kind, self.genre_id);
        run(
            client,
            move |c| c.genre(kind, id, page, BATCH),
            move |result| {
                let Some(this) = this.upgrade() else { return };
                this.loading.set(false);
                this.spinner.set_visible(false);
                match result {
                    Ok(batch) => this.add(batch),
                    Err(e) if this.seen.borrow().is_empty() => this.show_problem(e),
                    Err(e) => {
                        this.failed.set(true);
                        this.more.set_visible(true);
                        if let Some(ctx) = this.ctx.upgrade() {
                            ctx.toast(&e.to_string());
                        }
                    }
                }
            },
        );
    }

    fn add(self: &Rc<Self>, batch: seerr::Batch) {
        self.next_page.set(batch.next_page);
        for found in batch.found {
            if self.seen.borrow_mut().insert(found.key()) {
                let subtitle = card_subtitle(&found, false, false);
                self.grid
                    .append(&requestable_card(&self.ctx, found, &subtitle, None));
            }
        }
        self.stack.set_visible_child_name("content");
        if self.seen.borrow().is_empty() && batch.next_page.is_none() {
            self.show_nothing();
            return;
        }
        // Once laid out: more, if it doesn't reach the bottom of the window
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            if let Some(this) = weak.upgrade() {
                this.maybe_more();
            }
        });
    }

    fn show_nothing(&self) {
        let status = adw::StatusPage::builder()
            .icon_name("jelly-discover-symbolic")
            .title("Nothing to request here")
            .description("Everything Seerr has in this genre is in your library or requested")
            .vexpand(true)
            .build();
        self.stack.add_named(&status, Some("nothing"));
        self.stack.set_visible_child_name("nothing");
    }

    fn show_problem(self: &Rc<Self>, error: seerr::Error) {
        if let Some(old) = self.stack.child_by_name("problem") {
            self.stack.remove(&old);
        }
        let signed_out = matches!(error, seerr::Error::SignIn);
        if signed_out {
            session::clear_seerr();
        }
        let weak = Rc::downgrade(self);
        let again = Rc::new(move || {
            if let Some(this) = weak.upgrade() {
                this.stack.set_visible_child_name("loading");
                this.load_more();
            }
        });
        let c = self.ctx.clone();
        let problem = crate::ui::error_page(&error.to_string(), move || match c.upgrade() {
            Some(ctx) if signed_out => sign_in(&ctx, None, None, again.clone()),
            _ => again(),
        });
        self.stack.add_named(&problem, Some("problem"));
        self.stack.set_visible_child_name("problem");
    }
}
