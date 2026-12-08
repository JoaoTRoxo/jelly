//! Home: its own tab, with a carousel of new titles, Continue Watching, what's
//! on its way, the libraries and what's new in each; and Discover's next to
//! it, for what isn't in the library yet (from Seerr).

mod featured;
mod tabs;
mod watching;

pub use tabs::Tabs;

use super::Ctx;
use super::cards::{self, Shape};
use crate::api;
use adw::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

struct Home {
    views: Vec<api::Item>,
    continue_watching: Vec<api::Item>,
    latest: Vec<(api::Item, Vec<api::Item>)>,
}

/// Home's own tab: what loading fills in
struct HomeTab {
    content: gtk::Box,
    scroller: gtk::ScrolledWindow,
    /// Whether the carousel's at the top, under the header bar
    has_hero: Cell<bool>,
}

pub fn page(ctx: &Rc<Ctx>) -> adw::NavigationPage {
    // No side margins: the shelves run edge to edge
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(26)
        .margin_bottom(32)
        .build();
    let scroller = gtk::ScrolledWindow::builder()
        .child(&content)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    let home = Rc::new(HomeTab {
        content,
        scroller,
        has_hero: Cell::new(false),
    });
    let (tabs, page) = Tabs::new(ctx, home);
    *ctx.home.borrow_mut() = Rc::downgrade(&tabs);
    let weak = Rc::downgrade(&tabs);
    super::reloading_page(ctx, &page, move || {
        if let Some(tabs) = weak.upgrade() {
            load(&tabs);
        }
    });
    // Each time it's shown: Discover's tab, as Seerr's sign-in is now. The
    // page keeps the tabs while it's there
    page.connect_showing(move |_| tabs.sync());
    page
}

impl Tabs {
    /// Whether Home's tab starts under the header bar (with the carousel)
    fn set_home_hero(&self, has_hero: bool) {
        self.home.has_hero.set(has_hero);
        self.home
            .content
            .set_margin_top(if has_hero { 0 } else { 12 });
        self.update_header();
    }
}

fn load(tabs: &Rc<Tabs>) {
    let Some(ctx) = tabs.ctx() else { return };
    let content = tabs.home.content.clone();
    if content.first_child().is_none() {
        tabs.set_home_hero(false);
        content.append(&super::loading());
    }
    let weak = Rc::downgrade(tabs);
    super::run_result(&ctx, fetch, move |result| {
        let Some(tabs) = weak.upgrade() else { return };
        let Some(ctx) = tabs.ctx() else { return };
        super::clear(&content);
        match result {
            Ok(home) => {
                show(&ctx, &tabs, home);
                // Discover's ready by the time it's opened
                tabs.discover.warm();
            }
            Err(e) => {
                tabs.set_home_hero(false);
                let w = Rc::downgrade(&tabs);
                content.append(&super::error_page(&e.to_string(), move || {
                    if let Some(tabs) = w.upgrade() {
                        super::clear(&tabs.home.content);
                        load(&tabs);
                    }
                }));
            }
        }
    });
}

fn fetch(client: api::Client) -> api::Result<Home> {
    let views = client.views()?;
    let resume = client.resume()?;
    let next_up = client.next_up(None)?;
    let continue_watching = if resume.is_empty() {
        next_up
    } else if next_up.is_empty() {
        resume
    } else {
        let played = client.recently_played_episodes().unwrap_or_default();
        watching::merge_continue_watching(resume, next_up, &played)
    };
    let mut latest = Vec::new();
    for view in &views {
        if matches!(
            view.collection_type.as_deref(),
            Some("movies" | "tvshows" | "homevideos" | "boxsets") | None
        ) {
            latest.push((view.clone(), client.latest(&view.id).unwrap_or_default()));
        }
    }
    Ok(Home {
        views,
        continue_watching,
        latest,
    })
}

/// Fill Home's tab with what's playable, and what's on its way
fn show(ctx: &Rc<Ctx>, tabs: &Tabs, home: Home) {
    let content = &tabs.home.content;
    let featured = featured::featured(&home.latest);
    tabs.set_home_hero(!featured.is_empty());
    if !featured.is_empty() {
        content.append(&featured::carousel(ctx, &featured));
    }
    if !home.continue_watching.is_empty() {
        let cards: Vec<gtk::Button> = home
            .continue_watching
            .iter()
            .map(|item| {
                let (c, i) = (ctx.clone(), item.clone());
                cards::card(ctx, item, Shape::Thumb, move || super::play(&c, &i, false))
            })
            .collect();
        content.append(&cards::shelf("Continue Watching", cards, None));
    }
    // Requests on their way, from Seerr (hidden without any)
    content.append(&super::request::underway(ctx, None));
    if !home.views.is_empty() {
        let views = home
            .views
            .iter()
            .map(|view| {
                let (c, v) = (ctx.clone(), view.clone());
                cards::card(ctx, view, Shape::Thumb, move || {
                    c.nav.push(&super::library::page(&c, v.clone()))
                })
            })
            .collect();
        content.append(&cards::shelf("Libraries", views, None));
    }
    for (view, items) in home.latest.iter().filter(|(_, items)| !items.is_empty()) {
        let posters = items
            .iter()
            .map(|item| {
                let (c, i) = (ctx.clone(), item.clone());
                cards::card(ctx, item, Shape::Poster, move || super::open(&c, &i))
            })
            .collect();
        let (c, v) = (ctx.clone(), view.clone());
        let see_all = Box::new(move || c.nav.push(&super::library::page(&c, v.clone())));
        content.append(&cards::shelf(
            &format!("New in {}", view.name),
            posters,
            Some(see_all),
        ));
    }
    let has_library = !featured.is_empty()
        || !home.continue_watching.is_empty()
        || !home.views.is_empty()
        || home.latest.iter().any(|(_, items)| !items.is_empty());
    if !has_library {
        content.append(
            &adw::StatusPage::builder()
                .icon_name("folder-videos-symbolic")
                .title("Nothing here yet")
                .description("The server has no libraries for this account")
                .vexpand(true)
                .build(),
        );
    }
}
