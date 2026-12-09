//! Home's header bar and its two tabs, Home and Discover: switched in the
//! header bar (at the bottom of a narrow window) or with Alt+1 and Alt+2.
//! The header bar sits over the carousel at the top of either, clear until
//! the tab scrolls. Discover's tab is there while there's a Seerr.

use super::HomeTab;
use crate::ui::{Ctx, request};
use adw::prelude::*;
use gtk::glib;
use std::cell::Cell;
use std::rc::{Rc, Weak};

/// How narrow a window has the tabs at the bottom
const NARROW: f64 = 550.0;

pub struct Tabs {
    ctx: Weak<Ctx>,
    /// Not kept: the page keeps this
    page: glib::WeakRef<adw::NavigationPage>,
    stack: adw::ViewStack,
    toolbar: adw::ToolbarView,
    header: adw::HeaderBar,
    switcher: adw::ViewSwitcher,
    bar: adw::ViewSwitcherBar,
    narrow: Cell<bool>,
    pub(super) home: Rc<HomeTab>,
    pub(super) discover: Rc<request::Discover>,
}

impl Tabs {
    pub(super) fn new(ctx: &Rc<Ctx>, home: Rc<HomeTab>) -> (Rc<Tabs>, adw::NavigationPage) {
        let discover = request::Discover::new(ctx);
        let stack = adw::ViewStack::new();
        stack.add_titled_with_icon(&home.scroller, Some("home"), "Home", "mote-home-symbolic");
        stack.add_titled_with_icon(
            &discover.root,
            Some("discover"),
            "Discover",
            "mote-discover-symbolic",
        );
        let switcher = adw::ViewSwitcher::builder()
            .stack(&stack)
            .policy(adw::ViewSwitcherPolicy::Wide)
            .build();
        let bar = adw::ViewSwitcherBar::builder().stack(&stack).build();
        let header = adw::HeaderBar::builder()
            .show_title(false)
            .css_classes(["over-hero"])
            .build();
        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&stack));
        toolbar.add_bottom_bar(&bar);
        let bin = adw::BreakpointBin::builder()
            .child(&toolbar)
            .width_request(360)
            .height_request(294)
            .build();
        let breakpoint = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            NARROW,
            adw::LengthUnit::Sp,
        ));
        bin.add_breakpoint(breakpoint.clone());
        let page = adw::NavigationPage::builder()
            .title("Home")
            .tag("home")
            .child(&bin)
            .build();
        let tabs = Rc::new(Tabs {
            ctx: Rc::downgrade(ctx),
            page: page.downgrade(),
            stack,
            toolbar,
            header,
            switcher,
            bar,
            narrow: Cell::new(false),
            home,
            discover,
        });
        tabs.add_buttons(ctx);
        tabs.follow(&breakpoint);
        tabs.update_switcher();
        tabs.update_header();
        (tabs, page)
    }

    /// Search, and the menu and Refresh
    fn add_buttons(self: &Rc<Self>, ctx: &Rc<Ctx>) {
        let search = gtk::Button::builder()
            .icon_name("system-search-symbolic")
            .tooltip_text("Search (Ctrl+F)")
            .build();
        let weak = Rc::downgrade(ctx);
        search.connect_clicked(move |_| {
            if let Some(ctx) = weak.upgrade() {
                ctx.nav.push(&crate::ui::library::search_page(&ctx));
            }
        });
        self.header.pack_start(&search);
        self.header.pack_end(&menu(ctx));
        let refresh = gtk::Button::builder()
            .icon_name("view-refresh-symbolic")
            .tooltip_text("Refresh (F5)")
            .build();
        let weak = Rc::downgrade(self);
        refresh.connect_clicked(move |_| {
            if let Some(tabs) = weak.upgrade() {
                tabs.refresh();
            }
        });
        self.header.pack_end(&refresh);
    }

    /// Keep the header bar and the switchers in step with the tab, its
    /// scrolling, and the window's width
    fn follow(self: &Rc<Self>, breakpoint: &adw::Breakpoint) {
        for narrow in [true, false] {
            let weak = Rc::downgrade(self);
            let changed = move |_: &adw::Breakpoint| {
                if let Some(tabs) = weak.upgrade() {
                    tabs.narrow.set(narrow);
                    tabs.update_switcher();
                }
            };
            if narrow {
                breakpoint.connect_apply(changed);
            } else {
                breakpoint.connect_unapply(changed);
            }
        }
        let weak = Rc::downgrade(self);
        self.stack.connect_visible_child_name_notify(move |_| {
            if let Some(tabs) = weak.upgrade() {
                tabs.tab_changed();
            }
        });
        let weak = Rc::downgrade(self);
        self.home
            .scroller
            .vadjustment()
            .connect_value_changed(move |_| {
                if let Some(tabs) = weak.upgrade() {
                    tabs.update_header();
                }
            });
        let weak = Rc::downgrade(self);
        self.discover.connect_layout(move || {
            if let Some(tabs) = weak.upgrade() {
                tabs.update_header();
            }
        });
    }

    fn on_discover(&self) -> bool {
        self.stack.visible_child_name().as_deref() == Some("discover")
    }

    fn discover_shown(&self) -> bool {
        self.stack.page(&self.discover.root).is_visible()
    }

    /// Show the tab `name` ("home" or "discover"), if it's there
    pub fn select(&self, name: &str) {
        if name == "home" || self.discover_shown() {
            self.stack.set_visible_child_name(name);
        }
    }

    /// Reload the tab on screen: Discover fetches again what it kept
    pub fn refresh(&self) {
        if self.on_discover() {
            self.discover.show(true);
        } else if let Some(ctx) = self.ctx.upgrade() {
            ctx.refresh_visible();
        }
    }

    /// Have Discover's tab while there's a Seerr, and bring it up to date
    pub(super) fn sync(&self) {
        let available = request::Discover::available();
        self.stack.page(&self.discover.root).set_visible(available);
        if !available && self.on_discover() {
            self.stack.set_visible_child_name("home");
        }
        self.discover.sync();
        self.update_switcher();
        if self.on_discover() {
            self.discover.show(false);
        }
    }

    fn tab_changed(&self) {
        let discover = self.on_discover();
        if let Some(page) = self.page.upgrade() {
            // What the back button says on the pages opened from here
            page.set_title(if discover { "Discover" } else { "Home" });
        }
        if discover {
            self.discover.show(false);
        }
        self.update_header();
    }

    /// The tabs in the header bar, or at the bottom of a narrow window; none
    /// with Home on its own
    fn update_switcher(&self) {
        let shown = self.discover_shown();
        let in_header = shown && !self.narrow.get();
        self.header
            .set_title_widget(in_header.then_some(&self.switcher));
        self.header.set_show_title(in_header);
        self.bar.set_reveal(shown && self.narrow.get());
    }

    /// The header bar over the tab's carousel, if it has one: clear at the
    /// top, solid once anything scrolls under it
    pub(super) fn update_header(&self) {
        let (hero, scrolled) = if self.on_discover() {
            (self.discover.has_hero(), self.discover.scrolled())
        } else {
            let scrolled = self.home.scroller.vadjustment().value() > 0.0;
            (self.home.has_hero.get(), scrolled)
        };
        self.toolbar.set_extend_content_to_top_edge(hero);
        for (class, on) in [("on-hero", hero), ("scrolled", scrolled)] {
            if on {
                self.header.add_css_class(class);
            } else {
                self.header.remove_css_class(class);
            }
        }
    }

    pub(super) fn ctx(&self) -> Option<Rc<Ctx>> {
        self.ctx.upgrade()
    }
}

/// The menu: who's signed in where, Seerr's sign-in, and signing out
fn menu(ctx: &Rc<Ctx>) -> gtk::MenuButton {
    let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let popover = gtk::Popover::builder().child(&list).build();
    let button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text("Menu")
        .popover(&popover)
        .build();
    if let Some(s) = crate::session::load() {
        list.append(&dim_line(&format!("{} on {}", s.user_name, s.server)));
    }
    let seerr = gtk::Box::new(gtk::Orientation::Vertical, 0);
    list.append(&seerr);
    list.append(&separator());
    let weak = Rc::downgrade(ctx);
    list.append(&entry(&popover, "Appearance…", move || {
        if let Some(ctx) = weak.upgrade() {
            crate::ui::theme::show(&ctx);
        }
    }));
    list.append(&separator());
    let weak = Rc::downgrade(ctx);
    list.append(&entry(&popover, "Sign Out", move || {
        if let Some(ctx) = weak.upgrade() {
            ctx.sign_out(true);
        }
    }));
    // Seerr's sign-in, as it is when the menu opens
    let weak = Rc::downgrade(ctx);
    popover.connect_show(move |popover| {
        crate::ui::clear(&seerr);
        seerr.append(&separator());
        let w = weak.clone();
        if request::signed_in() {
            seerr.append(&dim_line("Signed in to Seerr"));
            seerr.append(&entry(popover, "Sign Out of Seerr", move || {
                if let Some(ctx) = w.upgrade() {
                    request::forget(&ctx);
                }
            }));
        } else {
            seerr.append(&entry(popover, "Sign In to Seerr…", move || {
                let Some(ctx) = w.upgrade() else { return };
                let again = Rc::downgrade(&ctx);
                request::sign_in(
                    &ctx,
                    None,
                    None,
                    Rc::new(move || {
                        if let Some(ctx) = again.upgrade() {
                            ctx.refresh_visible();
                        }
                    }),
                );
            }));
        }
    });
    button
}

fn dim_line(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(["dim-label"])
        .margin_start(12)
        .margin_end(12)
        .margin_top(6)
        .margin_bottom(6)
        .xalign(0.0)
        .build()
}

fn separator() -> gtk::Separator {
    gtk::Separator::builder()
        .margin_top(6)
        .margin_bottom(6)
        .build()
}

/// A menu entry that closes `popover` and does `action`
fn entry(popover: &gtk::Popover, label: &str, action: impl Fn() + 'static) -> gtk::Button {
    let button = gtk::Button::builder()
        .label(label)
        .css_classes(["flat"])
        .build();
    if let Some(l) = button.child().and_downcast::<gtk::Label>() {
        l.set_xalign(0.0);
    }
    let popover = popover.downgrade();
    button.connect_clicked(move |_| {
        if let Some(p) = popover.upgrade() {
            p.popdown();
        }
        action();
    });
    button
}
