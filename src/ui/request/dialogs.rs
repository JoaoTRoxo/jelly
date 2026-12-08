//! Requesting (a movie after a yes, a show's seasons after choosing them),
//! and signing in to Seerr with the Jellyfin password.

use super::*;
use crate::seerr::{self, Details, Found};
use crate::session;
use crate::ui::Ctx;
use adw::prelude::*;
use gtk::{gio, glib};
use std::rc::Rc;

/// What runs once asking to request is over: with true when something was
/// requested, false when it wasn't (cancelled, or it didn't work)
pub(super) type Then = Rc<dyn Fn(bool)>;

/// Request it: a movie after a yes, a show after choosing its seasons. `then`
/// runs once it's done.
pub(super) fn ask_to_request(ctx: &Rc<Ctx>, details: &Details, then: Then) {
    if client().is_none() {
        then(false);
        sign_in(ctx, None, None, Rc::new(move || then(false)));
        return;
    }
    if details.is_show() {
        choose_seasons(ctx, details, then);
    } else {
        confirm_movie(ctx, details, then);
    }
}

/// Look up `found` in Seerr (for a show's seasons and latest status) and ask to
/// request it, running `then` once that's over. Signed out, it's asked again
/// after signing in.
pub(super) fn quick_request(ctx: &Rc<Ctx>, found: &Found, then: Then) {
    let Some(client) = client() else {
        then(false);
        sign_in(ctx, None, None, again(ctx, found, then));
        return;
    };
    let (c, kind, id, f) = (
        Rc::downgrade(ctx),
        found.media_type.clone(),
        found.id,
        found.clone(),
    );
    run(
        client,
        move |client| client.details(&kind, id),
        move |result| {
            let Some(ctx) = c.upgrade() else { return };
            match result {
                Ok(details) if details.can_request() => ask_to_request(&ctx, &details, then),
                Ok(details) => {
                    ctx.toast(&format!(
                        "“{}” is already requested or in your library",
                        details.found().title()
                    ));
                    then(false);
                }
                Err(seerr::Error::SignIn) => {
                    session::clear_seerr();
                    then(false);
                    sign_in(&ctx, None, None, again(&ctx, &f, then));
                }
                Err(e) => {
                    ctx.toast(&e.to_string());
                    then(false);
                }
            }
        },
    );
}

/// `quick_request` again, once signed in
fn again(ctx: &Rc<Ctx>, found: &Found, then: Then) -> Rc<dyn Fn()> {
    let (c, f) = (Rc::downgrade(ctx), found.clone());
    Rc::new(move || {
        if let Some(ctx) = c.upgrade() {
            quick_request(&ctx, &f, then.clone());
        }
    })
}

fn confirm_movie(ctx: &Rc<Ctx>, details: &Details, then: Then) {
    let found = details.found();
    let overview: String = found
        .overview
        .as_deref()
        .unwrap_or_default()
        .chars()
        .take(400)
        .collect();
    let dialog = adw::AlertDialog::new(
        Some(&format!("Request {}?", name_year(&found))),
        Some(&overview),
    );
    dialog.add_responses(&[("cancel", "Cancel"), ("request", "Request")]);
    dialog.set_response_appearance("request", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("request"));
    dialog.set_close_response("cancel");
    let cancelled = then.clone();
    dialog.connect_response(Some("cancel"), move |_, _| cancelled(false));
    let c = Rc::downgrade(ctx);
    dialog.connect_response(Some("request"), move |_, _| {
        if let Some(ctx) = c.upgrade() {
            send(&ctx, &found, Vec::new(), then.clone());
        }
    });
    dialog.present(Some(&ctx.window));
}

/// A show's seasons to tick: the missing ones ticked, the rest greyed out with why
fn choose_seasons(ctx: &Rc<Ctx>, details: &Details, then: Then) {
    let found = details.found();
    if details.requestable().is_empty() {
        ctx.toast(&format!(
            "Every season of “{}” is requested or in the library",
            found.title()
        ));
        then(false);
        return;
    }
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    let mut ticks = Vec::new();
    for season in details.seasons.iter().filter(|s| s.season_number > 0) {
        let number = season.season_number;
        let taken = details.season_taken(number);
        let tick = gtk::CheckButton::builder()
            .active(true)
            .sensitive(taken.is_none())
            .valign(gtk::Align::Center)
            .build();
        let detail = match (taken, season.episode_count) {
            (Some(why), _) => why.to_string(),
            (None, Some(n)) => format!("{n} episode{}", if n == 1 { "" } else { "s" }),
            (None, None) => String::new(),
        };
        let row = adw::ActionRow::builder()
            .title(glib::markup_escape_text(&season.title()).as_str())
            .subtitle(detail)
            .activatable_widget(&tick)
            .build();
        row.add_prefix(&tick);
        list.append(&row);
        if taken.is_none() {
            ticks.push((number, tick));
        }
    }
    let scroller = gtk::ScrolledWindow::builder()
        .child(&list)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(360)
        .build();
    let dialog = adw::AlertDialog::new(
        Some(&format!("Request {}", name_year(&found))),
        Some("Which seasons?"),
    );
    dialog.set_extra_child(Some(&scroller));
    dialog.add_responses(&[("cancel", "Cancel"), ("request", "Request")]);
    dialog.set_response_appearance("request", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("request"));
    dialog.set_close_response("cancel");
    // Something to request, or nothing to do
    let ticks = Rc::new(ticks);
    for (_, tick) in ticks.iter() {
        let (d, t) = (dialog.downgrade(), ticks.clone());
        tick.connect_toggled(move |_| {
            if let Some(dialog) = d.upgrade() {
                dialog.set_response_enabled("request", t.iter().any(|(_, tick)| tick.is_active()));
            }
        });
    }
    let cancelled = then.clone();
    dialog.connect_response(Some("cancel"), move |_, _| cancelled(false));
    let c = Rc::downgrade(ctx);
    dialog.connect_response(Some("request"), move |_, _| {
        let seasons = ticks
            .iter()
            .filter(|(_, tick)| tick.is_active())
            .map(|(number, _)| *number)
            .collect();
        if let Some(ctx) = c.upgrade() {
            send(&ctx, &found, seasons, then.clone());
        }
    });
    dialog.present(Some(&ctx.window));
}

fn send(ctx: &Rc<Ctx>, found: &Found, seasons: Vec<i32>, then: Then) {
    let Some(client) = client() else {
        then(false);
        sign_in(ctx, None, None, Rc::new(|| {}));
        return;
    };
    let (c, key) = (Rc::downgrade(ctx), found.key());
    let (found, title) = (found.clone(), found.title().to_string());
    run(
        client,
        move |client| client.request(&found, &seasons),
        move |result| {
            let Some(ctx) = c.upgrade() else { return };
            let approved = match result {
                Ok(approved) => approved,
                Err(seerr::Error::SignIn) => {
                    session::clear_seerr();
                    then(false);
                    let again = then.clone();
                    sign_in(&ctx, None, None, Rc::new(move || again(false)));
                    return;
                }
                Err(e) => {
                    ctx.toast(&e.to_string());
                    then(false);
                    return;
                }
            };
            ctx.changed();
            mark_requested(key);
            ctx.toast(&if approved {
                format!("Requested “{title}”")
            } else {
                format!("Requested “{title}”: it needs approval")
            });
            then(true);
        },
    );
}

/// Sign in to Seerr with the Jellyfin account's password, then run `then`.
/// `problem`: why the last try didn't work; `url`: the address tried.
pub fn sign_in(ctx: &Rc<Ctx>, problem: Option<&str>, url: Option<String>, then: Rc<dyn Fn()>) {
    let Some(account) = session::load() else {
        return;
    };
    let saved = Some(session::settings().seerr_url).filter(|u| !u.is_empty());
    if let Some(url) = url.or(saved) {
        sign_in_dialog(ctx, problem, url, then);
        return;
    }
    // Not signed in before: look for Seerr next to the Jellyfin server first
    let (c, server, user_id, problem) = (
        Rc::downgrade(ctx),
        account.server,
        account.user_id,
        problem.map(String::from),
    );
    glib::spawn_future_local(async move {
        let fallback = seerr::default_url(&server);
        let expected_server = server.clone();
        let found = gio::spawn_blocking(move || seerr::find(&server))
            .await
            .ok()
            .flatten();
        if let Some(ctx) = c.upgrade()
            && ctx.is_session(&expected_server, &user_id)
        {
            sign_in_dialog(&ctx, problem.as_deref(), found.unwrap_or(fallback), then);
        }
    });
}

fn sign_in_dialog(ctx: &Rc<Ctx>, problem: Option<&str>, url: String, then: Rc<dyn Fn()>) {
    let Some(account) = session::load() else {
        return;
    };
    let address = adw::EntryRow::builder()
        .title("Seerr address")
        .text(&url)
        .build();
    let password = adw::PasswordEntryRow::builder()
        .title(format!("Jellyfin password for {}", account.user_name))
        .activates_default(true)
        .build();
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    list.append(&address);
    list.append(&password);
    let body = problem.unwrap_or(
        "Seerr checks your Jellyfin account. The app keeps Seerr's session, not your password.",
    );
    let dialog = adw::AlertDialog::new(Some("Sign In to Seerr"), Some(body));
    dialog.set_extra_child(Some(&list));
    dialog.add_responses(&[("cancel", "Cancel"), ("sign-in", "Sign In")]);
    dialog.set_response_appearance("sign-in", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("sign-in"));
    dialog.set_close_response("cancel");
    let (c, entry) = (Rc::downgrade(ctx), password.clone());
    dialog.connect_response(Some("sign-in"), move |_, _| {
        let (url, secret, user, server, user_id) = (
            address.text().trim().to_string(),
            entry.text().to_string(),
            account.user_name.clone(),
            account.server.clone(),
            account.user_id.clone(),
        );
        let (c, tried, then) = (c.clone(), url.clone(), then.clone());
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || seerr::sign_in(&url, &user, &secret)).await;
            let Some(ctx) = c.upgrade() else { return };
            if !ctx.is_session(&server, &user_id) {
                if let Ok(Ok(client)) = result {
                    gio::spawn_blocking(move || client.sign_out());
                }
                return;
            }
            match result.unwrap_or_else(|_| Err(seerr::Error::Server("Internal error".into()))) {
                Ok(client) => {
                    keep(client);
                    ctx.changed();
                    ctx.toast("Signed in to Seerr");
                    then();
                }
                Err(e) => sign_in(&ctx, Some(&e.to_string()), Some(tried), then),
            }
        });
    });
    dialog.present(Some(&ctx.window));
    dialog.set_focus(Some(&password));
}

/// Right after signing in to Jellyfin with a password, sign in to Seerr with
/// it too: at Seerr's last address, or wherever it's found next to the
/// Jellyfin server. Quietly, as there may be no Seerr; if Seerr's there and
/// this doesn't work, its address is kept, and Discover asks later.
pub fn sign_in_too(ctx: &Rc<Ctx>, server: String, user_id: String, user: String, password: String) {
    let saved = Some(session::settings().seerr_url).filter(|u| !u.is_empty());
    let c = Rc::downgrade(ctx);
    let expected_server = server.clone();
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(move || {
            let url = saved.or_else(|| seerr::find(&server))?;
            let signed_in = seerr::sign_in(&url, &user, &password);
            Some((url, signed_in))
        })
        .await;
        let (Some(ctx), Ok(Some((url, signed_in)))) = (c.upgrade(), result) else {
            return;
        };
        if !ctx.is_session(&expected_server, &user_id) {
            if let Ok(client) = signed_in {
                gio::spawn_blocking(move || client.sign_out());
            }
            return;
        }
        match signed_in {
            Ok(client) => {
                keep(client);
                ctx.toast("Signed in to Seerr too");
            }
            Err(e) => {
                eprintln!("couldn't sign in to Seerr: {e}");
                remember_url(&url);
            }
        }
        ctx.refresh_visible();
    });
}

/// Keep Seerr's address for next time
fn remember_url(url: &str) {
    let mut settings = session::settings();
    if settings.seerr_url != url {
        settings.seerr_url = url.to_string();
        session::save_settings(&settings);
    }
}

/// Save Seerr's session, and its address for next time
fn keep(client: seerr::Client) {
    session::save_seerr(&session::SeerrSession {
        url: client.url.clone(),
        cookie: client.cookie,
    });
    remember_url(&client.url);
}
