//! Recommendations on Home for movies and shows that aren't in the library
//! yet, from Seerr: personalized from what you've watched, plus Trending,
//! Popular Movies and Popular Shows. Clicking opens the title's page to
//! inspect and request it; right-clicking lets you request it straight away.

use super::dialogs::quick_request;
use super::*;
use crate::seerr::{self, Found};
use crate::ui::Ctx;
use crate::ui::cards;
use crate::{api, session};
use adw::prelude::*;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};

/// How many cards sit in each recommendation shelf (matching Jellyfin shelves)
const SHELF_LIMIT: usize = 16;
/// How many unowned titles to fetch per feed so shelves stay full after dedup
const FETCH_TARGET: usize = 28;
/// Maximum watched movies/shows used to seed "Recommended for You"
const MAX_SEEDS: usize = 4;

struct Shelf {
    title: &'static str,
    show_kind: bool,
    items: Vec<Found>,
}

/// Recommendation shelves for Home, hidden when Seerr isn't signed in or has
/// nothing to show. `watching` seeds personalized picks alongside recent watch
/// history; `show_separator` places a divider above the section when library
/// shelves appear above it.
pub fn discover(ctx: &Rc<Ctx>, watching: Vec<api::Item>, show_separator: bool) -> gtk::Box {
    let holder = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(26)
        .visible(false)
        .build();
    let Some(seerr) = client() else {
        return holder;
    };
    let jellyfin = ctx.client();
    let (weak_holder, weak_ctx) = (holder.downgrade(), Rc::downgrade(ctx));
    run(
        seerr,
        move |seerr| fetch_shelves(seerr, jellyfin.as_ref(), &watching),
        move |result| {
            let Some(holder) = weak_holder.upgrade() else {
                return;
            };
            let shelves = match result {
                Ok(shelves) if !shelves.is_empty() => shelves,
                Err(seerr::Error::SignIn) => {
                    session::clear_seerr();
                    return;
                }
                _ => return,
            };
            holder.append(&section_header(show_separator));
            for shelf in shelves {
                let cards: Vec<_> = shelf
                    .items
                    .into_iter()
                    .map(|found| card(&weak_ctx, found, shelf.show_kind))
                    .collect();
                holder.append(&cards::shelf(shelf.title, cards, None));
            }
            holder.set_visible(true);
        },
    );
    holder
}

fn section_header(show_separator: bool) -> gtk::Box {
    let section = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .margin_start(30)
        .margin_end(30)
        .build();
    if show_separator {
        section.append(
            &gtk::Separator::builder()
                .orientation(gtk::Orientation::Horizontal)
                .margin_top(6)
                .build(),
        );
    }
    let text = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .build();
    text.append(
        &gtk::Label::builder()
            .label("Discover")
            .xalign(0.0)
            .css_classes(["title-2"])
            .build(),
    );
    text.append(
        &gtk::Label::builder()
            .label("Not in your library yet — select a title to view or request")
            .xalign(0.0)
            .wrap(true)
            .css_classes(["dim-label"])
            .build(),
    );
    section.append(&text);
    section
}

/// A clickable poster card for an unowned Seerr title, with a right-click menu
/// to request it straight away or open its details page
pub(super) fn card(ctx: &Weak<Ctx>, found: Found, show_kind: bool) -> gtk::Button {
    let subtitle = card_subtitle(&found, show_kind);
    let (card, _, _) = poster(&found, &subtitle);
    let (c, f) = (ctx.clone(), found.clone());
    card.connect_clicked(move |_| open_page(&c, &f));
    let (c, f) = (ctx.clone(), found);
    cards::attach_menu(&card, move || {
        let mut entries: Vec<(String, Box<dyn Fn()>)> = Vec::new();
        let (ctx_req, found_req) = (c.clone(), f.clone());
        entries.push((
            "Request".into(),
            Box::new(move || {
                if let Some(ctx) = ctx_req.upgrade() {
                    let refresh = Rc::downgrade(&ctx);
                    quick_request(
                        &ctx,
                        &found_req,
                        Rc::new(move || {
                            if let Some(ctx) = refresh.upgrade() {
                                ctx.refresh_visible();
                            }
                        }),
                    );
                }
            }),
        ));
        let (ctx_open, found_open) = (c.clone(), f.clone());
        entries.push((
            "More Info".into(),
            Box::new(move || open_page(&ctx_open, &found_open)),
        ));
        entries
    });
    card
}

fn card_subtitle(found: &Found, show_kind: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(year) = found.year() {
        parts.push(year.to_string());
    }
    if show_kind {
        parts.push(if found.is_show() { "Show" } else { "Movie" }.into());
    }
    if let Some(score) = found.vote_average.filter(|s| *s > 0.0) {
        parts.push(format!("★ {score:.1}"));
    }
    parts.join(" · ")
}

fn fetch_shelves(
    seerr: &seerr::Client,
    jellyfin: Option<&api::Client>,
    watching: &[api::Item],
) -> seerr::Result<Vec<Shelf>> {
    let seeds = jellyfin
        .map(|j| watch_seeds(j, watching))
        .unwrap_or_default();
    let (for_you, trending, movies, shows) = std::thread::scope(|scope| {
        let s1 = seerr.clone();
        let personal = scope.spawn(move || fetch_personal(&s1, &seeds));
        let s2 = seerr.clone();
        let trending = scope.spawn(move || s2.trending(FETCH_TARGET));
        let s3 = seerr.clone();
        let movies = scope.spawn(move || s3.discover_movies(FETCH_TARGET));
        let s4 = seerr.clone();
        let shows = scope.spawn(move || s4.discover_shows(FETCH_TARGET));
        (
            personal.join().unwrap_or(Ok(Vec::new())),
            trending.join().unwrap_or(Ok(Vec::new())),
            movies.join().unwrap_or(Ok(Vec::new())),
            shows.join().unwrap_or(Ok(Vec::new())),
        )
    });
    for result in [&for_you, &trending, &movies, &shows] {
        if let Err(seerr::Error::SignIn) = result {
            return Err(seerr::Error::SignIn);
        }
    }
    Ok(build_shelves(
        for_you.unwrap_or_default(),
        trending.unwrap_or_default(),
        movies.unwrap_or_default(),
        shows.unwrap_or_default(),
    ))
}

fn fetch_personal(
    seerr: &seerr::Client,
    seeds: &[(&'static str, i64)],
) -> seerr::Result<Vec<Found>> {
    if seeds.is_empty() {
        return Ok(Vec::new());
    }
    let mut lists = Vec::new();
    let mut exclude = HashSet::new();
    for &(kind, id) in seeds {
        exclude.insert((kind == "tv", id));
        match seerr.recommendations(kind, id, SHELF_LIMIT) {
            Ok(items) => lists.push(items),
            Err(seerr::Error::SignIn) => return Err(seerr::Error::SignIn),
            // One bad or obscure TMDB id shouldn't drop the rest
            Err(_) => {}
        }
    }
    Ok(merge_recommendations(&lists, &exclude, SHELF_LIMIT))
}

/// Up to `MAX_SEEDS` recently watched movies and shows (by TMDB id) to seed
/// personalized recommendations
fn watch_seeds(jellyfin: &api::Client, watching: &[api::Item]) -> Vec<(&'static str, i64)> {
    let mut movie_tmdb = Vec::new();
    let mut lookup_ids = Vec::new();
    let mut seen_ids = HashSet::new();
    for item in watching {
        let id = match item.kind.as_str() {
            "Movie" => Some(&item.id),
            "Episode" => item.series_id.as_ref(),
            _ => None,
        };
        if let Some(id) = id
            && seen_ids.insert(id.clone())
        {
            lookup_ids.push(id.clone());
        }
    }
    if let Ok(played_movies) = jellyfin.recently_played_movies() {
        for movie in played_movies {
            if let Some(tmdb) = movie.tmdb_id()
                && !movie_tmdb.contains(&tmdb)
            {
                movie_tmdb.push(tmdb);
            }
        }
    }
    if let Ok(episodes) = jellyfin.recently_played_episodes() {
        for ep in episodes {
            if let Some(series_id) = ep.series_id
                && seen_ids.insert(series_id.clone())
            {
                lookup_ids.push(series_id);
                if lookup_ids.len() >= 10 {
                    break;
                }
            }
        }
    }
    let mut watching_movies = Vec::new();
    let mut show_tmdb = Vec::new();
    if let Ok(items) = jellyfin.items_with_provider_ids(&lookup_ids) {
        let by_id: HashMap<&str, &api::Item> = items.iter().map(|i| (i.id.as_str(), i)).collect();
        for id in &lookup_ids {
            let Some(item) = by_id.get(id.as_str()) else {
                continue;
            };
            let Some(tmdb) = item.tmdb_id() else { continue };
            match item.kind.as_str() {
                "Movie" if !watching_movies.contains(&tmdb) => watching_movies.push(tmdb),
                "Series" if !show_tmdb.contains(&tmdb) => show_tmdb.push(tmdb),
                _ => {}
            }
        }
    }
    for tmdb in movie_tmdb {
        if !watching_movies.contains(&tmdb) {
            watching_movies.push(tmdb);
        }
    }
    pick_seeds(watching_movies, show_tmdb, MAX_SEEDS)
}

/// Pick up to `limit` seeds, balancing movies and shows when both exist
fn pick_seeds(movies: Vec<i64>, shows: Vec<i64>, limit: usize) -> Vec<(&'static str, i64)> {
    let mut m = movies.into_iter();
    let mut s = shows.into_iter();
    let mut picks = Vec::with_capacity(limit);
    while picks.len() < limit {
        let before = picks.len();
        if let Some(id) = m.next() {
            picks.push(("movie", id));
        }
        if picks.len() < limit
            && let Some(id) = s.next()
        {
            picks.push(("tv", id));
        }
        if picks.len() == before {
            break;
        }
    }
    picks
}

/// Merge recommendations from several watched titles: titles recommended by
/// more than one watched item come first, and the rest interleave across seeds
fn merge_recommendations(
    lists: &[Vec<Found>],
    exclude: &HashSet<(bool, i64)>,
    limit: usize,
) -> Vec<Found> {
    let mut scores: HashMap<(bool, i64), (usize, usize, usize, Found)> = HashMap::new();
    for (seed_idx, list) in lists.iter().enumerate() {
        for (rank, found) in list.iter().enumerate() {
            let key = found.key();
            if exclude.contains(&key) || !found.not_in_library() {
                continue;
            }
            scores
                .entry(key)
                .and_modify(|(count, best_rank, best_seed, _)| {
                    *count += 1;
                    if (rank, seed_idx) < (*best_rank, *best_seed) {
                        *best_rank = rank;
                        *best_seed = seed_idx;
                    }
                })
                .or_insert_with(|| (1, rank, seed_idx, found.clone()));
        }
    }
    let mut ranked: Vec<_> = scores.into_values().collect();
    ranked.sort_by_key(|(count, rank, seed_idx, _)| (Reverse(*count), *rank, *seed_idx));
    ranked
        .into_iter()
        .take(limit)
        .map(|(_, _, _, found)| found)
        .collect()
}

/// Arrange the recommendation shelves in priority order, showing each title at
/// most once across them
fn build_shelves(
    for_you: Vec<Found>,
    trending: Vec<Found>,
    movies: Vec<Found>,
    shows: Vec<Found>,
) -> Vec<Shelf> {
    let mut seen = HashSet::new();
    let sources = [
        ("Recommended for You", true, for_you),
        ("Trending", true, trending),
        ("Popular Movies", false, movies),
        ("Popular Shows", false, shows),
    ];
    let mut shelves = Vec::new();
    for (title, show_kind, items) in sources {
        let unique: Vec<Found> = items
            .into_iter()
            .filter(|f| f.not_in_library() && seen.insert(f.key()))
            .take(SHELF_LIMIT)
            .collect();
        if !unique.is_empty() {
            shelves.push(Shelf {
                title,
                show_kind,
                items: unique,
            });
        }
    }
    shelves
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(kind: &str, id: i64, title: &str) -> Found {
        Found {
            id,
            media_type: kind.into(),
            title: (kind == "movie").then(|| title.into()),
            name: (kind == "tv").then(|| title.into()),
            ..Default::default()
        }
    }

    #[test]
    fn picks_balanced_movie_and_show_seeds() {
        assert_eq!(
            pick_seeds(vec![1, 2, 3], vec![10, 20, 30], 4),
            vec![("movie", 1), ("tv", 10), ("movie", 2), ("tv", 20)]
        );
        assert_eq!(
            pick_seeds(vec![1], vec![10, 20, 30, 40], 4),
            vec![("movie", 1), ("tv", 10), ("tv", 20), ("tv", 30)]
        );
        assert_eq!(
            pick_seeds(Vec::new(), vec![10, 20], 4),
            vec![("tv", 10), ("tv", 20)]
        );
    }

    #[test]
    fn merges_recommendations_preferring_shared_picks_and_excluding_seeds() {
        let a = vec![
            found("movie", 1, "Seed Itself"),
            found("movie", 2, "First A"),
            found("movie", 3, "Shared"),
        ];
        let b = vec![
            found("movie", 4, "First B"),
            found("movie", 3, "Shared"),
            found("movie", 5, "Second B"),
        ];
        let exclude = HashSet::from([(false, 1)]);
        let merged = merge_recommendations(&[a, b], &exclude, 10);
        let ids: Vec<i64> = merged.iter().map(|f| f.id).collect();
        // Shared (id 3) ranks first, then interleaved by rank across seeds; seed 1 excluded
        assert_eq!(ids, [3, 4, 2, 5]);
    }

    #[test]
    fn deduplicates_across_shelves_and_drops_empty_ones() {
        let for_you = vec![found("movie", 1, "Dune"), found("tv", 1, "Severance")];
        let trending = vec![
            found("movie", 1, "Dune"),
            found("movie", 2, "Arrival"),
            found("tv", 1, "Severance"),
        ];
        let movies = vec![
            found("movie", 2, "Arrival"),
            found("movie", 3, "Interstellar"),
        ];
        let shows = vec![found("tv", 1, "Severance")];
        let shelves = build_shelves(for_you, trending, movies, shows);
        let summary: Vec<(&str, Vec<i64>)> = shelves
            .iter()
            .map(|s| (s.title, s.items.iter().map(|f| f.id).collect()))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("Recommended for You", vec![1, 1]),
                ("Trending", vec![2]),
                ("Popular Movies", vec![3]),
            ]
        );
    }

    #[test]
    fn formats_card_subtitles() {
        let mut movie = found("movie", 1, "Arrival");
        movie.release_date = Some("2016-11-11".into());
        movie.vote_average = Some(7.64);
        assert_eq!(card_subtitle(&movie, true), "2016 · Movie · ★ 7.6");
        assert_eq!(card_subtitle(&movie, false), "2016 · ★ 7.6");

        let mut show = found("tv", 2, "New Show");
        show.first_air_date = Some("2026-04-01".into());
        show.vote_average = Some(0.0);
        assert_eq!(card_subtitle(&show, true), "2026 · Show");
        assert_eq!(card_subtitle(&show, false), "2026");
    }
}
