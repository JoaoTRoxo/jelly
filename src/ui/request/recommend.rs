//! What Discover shows, fetched from Seerr all at once: picks from what's
//! been watched ("Top Picks for You", "Because You Watched …"), Trending,
//! Popular Movies and Shows, Coming Soon, and the genres to browse. Then
//! arranged into shelves for the All / Movies / Shows filter, each title on
//! one shelf only.

use crate::api;
use crate::seerr::{self, Found, Genre};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

/// How many cards a shelf has (as many as Jellyfin's)
pub const SHELF_LIMIT: usize = 16;
/// How many titles each list is fetched for, so shelves stay full once
/// titles shown on an earlier shelf are left out
const FETCH_TARGET: usize = 28;
/// How many watched movies and shows recommendations come from
const MAX_SEEDS: usize = 4;
/// How many "Because You Watched" shelves there are at most
const MAX_BECAUSE: usize = 3;
/// The fewest titles a shelf of picks shows with
const MIN_PICKS: usize = 3;
/// How many trending titles the hero carousel shows
pub const HERO_COUNT: usize = 5;

/// A watched movie or show that recommendations come from
#[derive(Debug, Clone, PartialEq)]
pub struct Seed {
    /// movie or tv
    pub kind: &'static str,
    pub tmdb_id: i64,
    pub title: String,
}

impl Seed {
    fn key(&self) -> (bool, i64) {
        (self.kind == "tv", self.tmdb_id)
    }
}

/// Everything Discover shows, as Seerr has it
#[derive(Debug, Default)]
pub struct Discovered {
    /// Each seed's recommendations, the most recently watched first
    pub personal: Vec<(Seed, Vec<Found>)>,
    pub trending: Vec<Found>,
    pub movies: Vec<Found>,
    pub shows: Vec<Found>,
    /// Movies and shows coming out soon, taking turns
    pub upcoming: Vec<Found>,
    pub movie_genres: Vec<Genre>,
    pub tv_genres: Vec<Genre>,
}

/// Which titles Discover's shelves show
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Movies,
    Shows,
}

impl Filter {
    pub fn admits(self, found: &Found) -> bool {
        match self {
            Filter::All => true,
            Filter::Movies => !found.is_show(),
            Filter::Shows => found.is_show(),
        }
    }
}

/// A title on a shelf, and why it's recommended, if it is
#[derive(Debug, Clone)]
pub struct Pick {
    pub found: Found,
    pub reason: Option<String>,
}

#[derive(Debug)]
pub struct Shelf {
    pub title: String,
    /// Whether its cards say "Movie" or "Show" (when it has both)
    pub show_kind: bool,
    /// Whether its cards say when it comes out, rather than the year
    pub dated: bool,
    pub picks: Vec<Pick>,
}

/// Fetch everything Discover shows, the lists all at once. Only a list's
/// failing on its own leaves it empty; Seerr's sign-in ending, or every list
/// failing, is an error.
pub fn fetch(seerr: &seerr::Client, jellyfin: Option<&api::Client>) -> seerr::Result<Discovered> {
    std::thread::scope(|scope| {
        let trending = scope.spawn(|| seerr.trending(FETCH_TARGET + HERO_COUNT));
        let movies = scope.spawn(|| seerr.discover_movies(FETCH_TARGET));
        let shows = scope.spawn(|| seerr.discover_shows(FETCH_TARGET));
        let upcoming_movies = scope.spawn(|| seerr.upcoming("movie", SHELF_LIMIT));
        let upcoming_shows = scope.spawn(|| seerr.upcoming("tv", SHELF_LIMIT));
        let movie_genres = scope.spawn(|| seerr.genres("movie"));
        let tv_genres = scope.spawn(|| seerr.genres("tv"));
        // Meanwhile, what's been watched, and then what it recommends
        let seeds = jellyfin.map(watch_seeds).unwrap_or_default();
        let personal: Vec<_> = seeds
            .into_iter()
            .map(|seed| {
                let (kind, id) = (seed.kind, seed.tmdb_id);
                (
                    seed,
                    scope.spawn(move || seerr.recommendations(kind, id, FETCH_TARGET)),
                )
            })
            .collect();
        let lists = [
            joined(trending),
            joined(movies),
            joined(shows),
            joined(upcoming_movies),
            joined(upcoming_shows),
        ];
        let personal: Vec<_> = personal
            .into_iter()
            .map(|(seed, handle)| (seed, joined(handle)))
            .collect();
        let genres = [joined(movie_genres), joined(tv_genres)];
        let signed_out = lists
            .iter()
            .chain(personal.iter().map(|(_, r)| r))
            .any(|r| matches!(r, Err(seerr::Error::SignIn)))
            || genres
                .iter()
                .any(|r| matches!(r, Err(seerr::Error::SignIn)));
        if signed_out {
            return Err(seerr::Error::SignIn);
        }
        // Trending and Popular all failing: Seerr's not there, or not well
        if let [Err(e), Err(_), Err(_), ..] = &lists {
            return Err(e.clone());
        }
        let [trending, movies, shows, upcoming_movies, upcoming_shows] =
            lists.map(Result::unwrap_or_default);
        let [movie_genres, tv_genres] = genres.map(Result::unwrap_or_default);
        Ok(Discovered {
            personal: personal
                .into_iter()
                .filter_map(|(seed, r)| Some((seed, r.ok()?)))
                .collect(),
            trending,
            movies,
            shows,
            upcoming: interleave(upcoming_movies, upcoming_shows),
            movie_genres,
            tv_genres,
        })
    })
}

fn joined<T>(handle: std::thread::ScopedJoinHandle<'_, seerr::Result<T>>) -> seerr::Result<T> {
    handle
        .join()
        .unwrap_or_else(|_| Err(seerr::Error::Server("Internal error".into())))
}

/// `a` and `b` taking turns
fn interleave(a: Vec<Found>, b: Vec<Found>) -> Vec<Found> {
    let mut merged = Vec::with_capacity(a.len() + b.len());
    let (mut a, mut b) = (a.into_iter(), b.into_iter());
    loop {
        match (a.next(), b.next()) {
            (None, None) => return merged,
            (x, y) => merged.extend(x.into_iter().chain(y)),
        }
    }
}

/// Up to `MAX_SEEDS` movies and shows watched lately (with their TMDB ids),
/// the ones being watched first: what recommendations come from
fn watch_seeds(jellyfin: &api::Client) -> Vec<Seed> {
    let mut lookup_ids = Vec::new();
    let mut seen_ids = HashSet::new();
    let watching = jellyfin.resume().unwrap_or_default();
    let next_up = jellyfin.next_up(None).unwrap_or_default();
    let played = jellyfin.recently_played_episodes().unwrap_or_default();
    for item in watching.iter().chain(&next_up).chain(&played) {
        let id = match item.kind.as_str() {
            "Movie" => Some(&item.id),
            "Episode" => item.series_id.as_ref(),
            _ => None,
        };
        if let Some(id) = id
            && lookup_ids.len() < 12
            && seen_ids.insert(id.clone())
        {
            lookup_ids.push(id.clone());
        }
    }
    let mut movies: Vec<(i64, String)> = Vec::new();
    let mut shows: Vec<(i64, String)> = Vec::new();
    let mut add = |item: &api::Item| {
        let Some(tmdb) = item.tmdb_id() else { return };
        let list = match item.kind.as_str() {
            "Movie" => &mut movies,
            "Series" => &mut shows,
            _ => return,
        };
        if !list.iter().any(|(id, _)| *id == tmdb) {
            list.push((tmdb, item.name.clone()));
        }
    };
    if let Ok(items) = jellyfin.items_with_provider_ids(&lookup_ids) {
        let by_id: HashMap<&str, &api::Item> = items.iter().map(|i| (i.id.as_str(), i)).collect();
        for id in &lookup_ids {
            if let Some(item) = by_id.get(id.as_str()) {
                add(item);
            }
        }
    }
    for movie in jellyfin.recently_played_movies().unwrap_or_default() {
        add(&movie);
    }
    pick_seeds(movies, shows, MAX_SEEDS)
}

/// Up to `limit` seeds, taking turns between movies and shows
fn pick_seeds(movies: Vec<(i64, String)>, shows: Vec<(i64, String)>, limit: usize) -> Vec<Seed> {
    let seed = |kind, (tmdb_id, title)| Seed {
        kind,
        tmdb_id,
        title,
    };
    let mut movies = movies.into_iter().map(|m| seed("movie", m));
    let mut shows = shows.into_iter().map(|s| seed("tv", s));
    let mut picks = Vec::with_capacity(limit);
    while picks.len() < limit {
        let before = picks.len();
        picks.extend(movies.next());
        if picks.len() < limit {
            picks.extend(shows.next());
        }
        if picks.len() == before {
            break;
        }
    }
    picks
}

/// "Because you watched Severance", "… Severance and Dune", "… A, B and C"
fn because(titles: &[&str]) -> String {
    let names = match titles {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    format!("Because you watched {names}")
}

/// Which seeds recommend a title, and how highly
struct Agreement<'a> {
    seeds: Vec<usize>,
    /// Its best rank, and the first seed to rank it so
    best: (usize, usize),
    found: &'a Found,
}

/// What more than one seed recommends, the most agreed on first: "Top Picks
/// for You" (with whose recommendation each is), once there are enough
fn top_picks(personal: &[(Seed, Vec<Found>)], exclude: &HashSet<(bool, i64)>) -> Vec<Pick> {
    let mut scores: HashMap<(bool, i64), Agreement> = HashMap::new();
    for (seed_idx, (_, list)) in personal.iter().enumerate() {
        for (rank, found) in list.iter().enumerate() {
            let key = found.key();
            if exclude.contains(&key) || !found.not_in_library() {
                continue;
            }
            let entry = scores.entry(key).or_insert(Agreement {
                seeds: Vec::new(),
                best: (rank, seed_idx),
                found,
            });
            if !entry.seeds.contains(&seed_idx) {
                entry.seeds.push(seed_idx);
            }
            entry.best = entry.best.min((rank, seed_idx));
        }
    }
    let mut agreed: Vec<Agreement> = scores.into_values().filter(|a| a.seeds.len() > 1).collect();
    agreed.sort_by_key(|a| (Reverse(a.seeds.len()), a.best));
    if agreed.len() < MIN_PICKS {
        return Vec::new();
    }
    agreed
        .into_iter()
        .take(SHELF_LIMIT)
        .map(|mut a| {
            a.seeds.sort_unstable();
            let titles: Vec<&str> = a
                .seeds
                .iter()
                .map(|&i| personal[i].0.title.as_str())
                .collect();
            Pick {
                found: a.found.clone(),
                reason: Some(because(&titles)),
            }
        })
        .collect()
}

/// The first `SHELF_LIMIT` of `items` that the filter admits and aren't on an
/// earlier shelf (marking them seen)
fn fresh<'a>(
    items: impl IntoIterator<Item = &'a Found>,
    filter: Filter,
    seen: &mut HashSet<(bool, i64)>,
    reason: Option<&str>,
) -> Vec<Pick> {
    items
        .into_iter()
        .filter(|f| filter.admits(f) && f.not_in_library() && seen.insert(f.key()))
        .take(SHELF_LIMIT)
        .map(|found| Pick {
            found: found.clone(),
            reason: reason.map(String::from),
        })
        .collect()
}

/// The hero carousel's titles: the first trending ones with a backdrop
pub fn hero(discovered: &Discovered) -> Vec<Found> {
    discovered
        .trending
        .iter()
        .filter(|f| f.backdrop_path.is_some() && f.not_in_library())
        .take(HERO_COUNT)
        .cloned()
        .collect()
}

/// Discover's shelves for `filter`, in order, without the hero's titles or
/// any title twice, and without empty ones
pub fn shelves(discovered: &Discovered, filter: Filter) -> Vec<Shelf> {
    let mut seen: HashSet<(bool, i64)> = hero(discovered).iter().map(Found::key).collect();
    let personal: Vec<(Seed, Vec<Found>)> = discovered
        .personal
        .iter()
        .map(|(seed, items)| {
            let admitted = items.iter().filter(|f| filter.admits(f)).cloned();
            (seed.clone(), admitted.collect())
        })
        .collect();
    let seeds: HashSet<(bool, i64)> = personal.iter().map(|(seed, _)| seed.key()).collect();
    seen.extend(&seeds);
    let mixed = filter == Filter::All;
    let mut shelves = Vec::new();
    let mut add = |title: String, show_kind: bool, dated: bool, picks: Vec<Pick>, least: usize| {
        if picks.len() >= least.max(1) {
            shelves.push(Shelf {
                title,
                show_kind,
                dated,
                picks,
            });
        }
    };
    let top = top_picks(&personal, &seen);
    seen.extend(top.iter().map(|p| p.found.key()));
    add("Top Picks for You".into(), mixed, false, top, MIN_PICKS);
    let mut because_shelves = 0;
    for (seed, items) in &personal {
        if because_shelves == MAX_BECAUSE {
            break;
        }
        let reason = because(&[seed.title.as_str()]);
        // Too few for a shelf: they can go on the others
        let mut tried = seen.clone();
        let picks = fresh(items, filter, &mut tried, Some(&reason));
        if picks.len() >= MIN_PICKS {
            seen = tried;
            because_shelves += 1;
            add(
                format!("Because You Watched {}", seed.title),
                false,
                false,
                picks,
                1,
            );
        }
    }
    let lists = [
        ("Trending", mixed, false, &discovered.trending),
        ("Popular Movies", false, false, &discovered.movies),
        ("Popular Shows", false, false, &discovered.shows),
        ("Coming Soon", mixed, true, &discovered.upcoming),
    ];
    for (title, show_kind, dated, items) in lists {
        let picks = fresh(items, filter, &mut seen, None);
        add(title.into(), show_kind, dated, picks, 1);
    }
    shelves
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(kind: &str, id: i64) -> Found {
        Found {
            id,
            media_type: kind.into(),
            title: (kind == "movie").then(|| format!("Movie {id}")),
            name: (kind == "tv").then(|| format!("Show {id}")),
            ..Default::default()
        }
    }

    fn movies(ids: impl IntoIterator<Item = i64>) -> Vec<Found> {
        ids.into_iter().map(|id| found("movie", id)).collect()
    }

    fn shows(ids: impl IntoIterator<Item = i64>) -> Vec<Found> {
        ids.into_iter().map(|id| found("tv", id)).collect()
    }

    fn seed(kind: &'static str, tmdb_id: i64, title: &str) -> Seed {
        Seed {
            kind,
            tmdb_id,
            title: title.into(),
        }
    }

    /// Each shelf's title and its titles' keys
    fn summary(shelves: &[Shelf]) -> Vec<(String, Vec<(bool, i64)>)> {
        shelves
            .iter()
            .map(|s| {
                (
                    s.title.clone(),
                    s.picks.iter().map(|p| p.found.key()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn picks_seeds_taking_turns_with_their_titles() {
        let titled = |ids: &[i64]| -> Vec<(i64, String)> {
            ids.iter().map(|id| (*id, format!("T{id}"))).collect()
        };
        let keys = |seeds: Vec<Seed>| -> Vec<(&'static str, i64)> {
            seeds.into_iter().map(|s| (s.kind, s.tmdb_id)).collect()
        };
        assert_eq!(
            keys(pick_seeds(titled(&[1, 2, 3]), titled(&[10, 20, 30]), 4)),
            [("movie", 1), ("tv", 10), ("movie", 2), ("tv", 20)]
        );
        assert_eq!(
            keys(pick_seeds(titled(&[1]), titled(&[10, 20, 30, 40]), 4)),
            [("movie", 1), ("tv", 10), ("tv", 20), ("tv", 30)]
        );
        let picks = pick_seeds(Vec::new(), titled(&[10]), 4);
        assert_eq!(picks, [seed("tv", 10, "T10")]);
    }

    #[test]
    fn says_why_its_recommended() {
        assert_eq!(because(&["Severance"]), "Because you watched Severance");
        assert_eq!(
            because(&["Severance", "Dune"]),
            "Because you watched Severance and Dune"
        );
        assert_eq!(because(&["A", "B", "C"]), "Because you watched A, B and C");
    }

    #[test]
    fn top_picks_are_what_several_seeds_agree_on() {
        let personal = vec![
            (seed("movie", 100, "Dune"), movies([100, 1, 2, 3, 4, 50])),
            (seed("movie", 200, "Arrival"), movies([4, 3, 9, 2, 1])),
            (seed("movie", 300, "Alien"), movies([3, 7])),
        ];
        let exclude = HashSet::from([(false, 100), (false, 200), (false, 300)]);
        let picks = top_picks(&personal, &exclude);
        let ids: Vec<i64> = picks.iter().map(|p| p.found.id).collect();
        // 3 by all three seeds; then 4, 1 and 2 by two, the best ranked first
        assert_eq!(ids, [3, 4, 1, 2]);
        assert_eq!(
            picks[0].reason.as_deref(),
            Some("Because you watched Dune, Arrival and Alien")
        );
        assert_eq!(
            picks[2].reason.as_deref(),
            Some("Because you watched Dune and Arrival")
        );
        // Too little agreement for a shelf
        let few = vec![
            (seed("movie", 100, "Dune"), movies([1, 2])),
            (seed("movie", 200, "Arrival"), movies([2, 3])),
        ];
        assert!(top_picks(&few, &HashSet::new()).is_empty());
    }

    #[test]
    fn arranges_named_shelves_without_repeats() {
        let mut trending = movies([60, 61]);
        for f in &mut trending {
            f.backdrop_path = Some("/b.jpg".into());
        }
        trending.extend(movies([1, 62]));
        trending.extend(shows([70]));
        let discovered = Discovered {
            personal: vec![
                (seed("tv", 500, "Severance"), shows([500, 70, 71, 72, 73])),
                (seed("movie", 100, "Dune"), movies([1, 2, 3, 4])),
                (seed("movie", 200, "Arrival"), movies([1, 2, 3, 5])),
                (seed("movie", 300, "Alien"), movies([9])),
            ],
            trending,
            movies: movies([1, 60, 80]),
            shows: shows([70, 90]),
            upcoming: interleave(movies([95]), shows([96])),
            ..Default::default()
        };
        let hero: Vec<i64> = hero(&discovered).iter().map(|f| f.id).collect();
        assert_eq!(hero, [60, 61]);
        let all = shelves(&discovered, Filter::All);
        let titles: Vec<&str> = all.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Top Picks for You",
                "Because You Watched Severance",
                "Trending",
                "Popular Movies",
                "Popular Shows",
                "Coming Soon",
            ]
        );
        let summary = summary(&all);
        assert_eq!(summary[0].1, [(false, 1), (false, 2), (false, 3)]);
        assert_eq!(
            summary[1].1,
            [(true, 70), (true, 71), (true, 72), (true, 73)]
        );
        // Neither the hero's titles nor ones on the shelves above
        assert_eq!(summary[2].1, [(false, 62)]);
        assert_eq!(summary[3].1, [(false, 80)]);
        assert_eq!(summary[4].1, [(true, 90)]);
        assert_eq!(summary[5].1, [(false, 95), (true, 96)]);
        assert_eq!(
            all[1].picks[0].reason.as_deref(),
            Some("Because you watched Severance")
        );
        assert!(all[0].show_kind && all[5].show_kind && all[5].dated);
        assert!(all[2].picks[0].reason.is_none() && !all[3].show_kind);
    }

    #[test]
    fn filters_shelves_to_movies_or_shows() {
        let discovered = Discovered {
            personal: vec![(seed("tv", 500, "Severance"), shows([71, 72, 73]))],
            trending: interleave(movies([1, 2]), shows([3, 4])),
            movies: movies([5]),
            shows: shows([6]),
            upcoming: interleave(movies([7]), shows([8])),
            ..Default::default()
        };
        let only_movies = summary(&shelves(&discovered, Filter::Movies));
        assert_eq!(
            only_movies,
            [
                ("Trending".to_string(), vec![(false, 1), (false, 2)]),
                ("Popular Movies".to_string(), vec![(false, 5)]),
                ("Coming Soon".to_string(), vec![(false, 7)]),
            ]
        );
        let only_shows = shelves(&discovered, Filter::Shows);
        let titles: Vec<&str> = only_shows.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Because You Watched Severance",
                "Trending",
                "Popular Shows",
                "Coming Soon"
            ]
        );
        // One kind only: no need to say which
        assert!(only_shows.iter().all(|s| !s.show_kind));
        assert!(Filter::Shows.admits(&found("tv", 1)) && !Filter::Shows.admits(&found("movie", 1)));
    }

    #[test]
    fn leaves_out_what_was_requested_or_is_in_the_library() {
        let mut owned = found("movie", 2);
        owned.media_info = Some(seerr::MediaInfo {
            status: seerr::AVAILABLE,
            ..Default::default()
        });
        let discovered = Discovered {
            trending: vec![found("movie", 1), owned],
            ..Default::default()
        };
        assert_eq!(
            summary(&shelves(&discovered, Filter::All)),
            [("Trending".to_string(), vec![(false, 1)])]
        );
        assert!(shelves(&Discovered::default(), Filter::All).is_empty());
    }
}
