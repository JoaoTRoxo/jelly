//! Seerr's lists of movies and shows to discover: trending, popular, coming
//! soon, by genre, and recommended from a title. What's already in the
//! library, or requested, is left out.

use super::{Client, Error, Found, Genre, Result};
use serde::Deserialize;
use std::collections::HashSet;

/// How many pages one call goes through looking for titles not in the library
const MAX_PAGES: u32 = 3;

/// A page of one of Seerr's lists
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Page {
    total_pages: u32,
    results: Vec<Found>,
}

/// Some of a long list (a genre's), and the page to go on from, if any
#[derive(Debug, Default)]
pub struct Batch {
    pub found: Vec<Found>,
    pub next_page: Option<u32>,
}

/// Where Seerr's lists of movies (`kind` movie) or shows (tv) are
fn discover_path(kind: &str) -> &'static str {
    if kind == "tv" {
        "/api/v1/discover/tv"
    } else {
        "/api/v1/discover/movies"
    }
}

/// movie or tv, whatever else `kind` says
fn media_kind(kind: &str) -> &'static str {
    if kind == "tv" { "tv" } else { "movie" }
}

/// Add `results`' movies and shows that aren't in the library or requested
/// yet to `collected`, once each, until there are `want`. Results without a
/// kind (lists of only movies or only shows) are `fallback_kind`. True once
/// there are `want`.
fn collect_unowned(
    results: Vec<Found>,
    fallback_kind: Option<&str>,
    seen: &mut HashSet<(bool, i64)>,
    collected: &mut Vec<Found>,
    want: usize,
) -> bool {
    for mut found in results {
        if collected.len() >= want {
            break;
        }
        if found.media_type.is_empty()
            && let Some(kind) = fallback_kind
        {
            found.media_type = kind.to_string();
        }
        if matches!(found.media_type.as_str(), "movie" | "tv")
            && found.not_in_library()
            && seen.insert(found.key())
        {
            collected.push(found);
        }
    }
    collected.len() >= want
}

impl Client {
    /// Trending movies and shows that aren't in the library or requested yet
    pub fn trending(&self, want: usize) -> Result<Vec<Found>> {
        self.unowned_pages("/api/v1/discover/trending", None, want)
    }

    /// Popular movies that aren't in the library or requested yet
    pub fn discover_movies(&self, want: usize) -> Result<Vec<Found>> {
        self.unowned_pages(discover_path("movie"), Some("movie"), want)
    }

    /// Popular shows that aren't in the library or requested yet
    pub fn discover_shows(&self, want: usize) -> Result<Vec<Found>> {
        self.unowned_pages(discover_path("tv"), Some("tv"), want)
    }

    /// Movies (`kind` movie) or shows (tv) coming out soon, not requested yet
    pub fn upcoming(&self, kind: &str, want: usize) -> Result<Vec<Found>> {
        let kind = media_kind(kind);
        let path = format!("{}/upcoming", discover_path(kind));
        self.unowned_pages(&path, Some(kind), want)
    }

    /// Movies or shows recommended from a TMDB title, not in the library yet
    pub fn recommendations(
        &self,
        media_type: &str,
        tmdb_id: i64,
        want: usize,
    ) -> Result<Vec<Found>> {
        let kind = media_kind(media_type);
        self.unowned_pages(
            &format!("/api/v1/{kind}/{tmdb_id}/recommendations"),
            Some(kind),
            want,
        )
    }

    /// TMDB's genres for movies (`kind` movie) or shows (tv)
    pub fn genres(&self, kind: &str) -> Result<Vec<Genre>> {
        let genres: Vec<Genre> = self.get(&format!("/api/v1/genres/{}", media_kind(kind)))?;
        Ok(genres.into_iter().filter(|g| !g.name.is_empty()).collect())
    }

    /// Movies (`kind` movie) or shows (tv) of a genre that aren't in the
    /// library yet, from `page` on, until there are about `want` of them
    pub fn genre(&self, kind: &str, genre_id: i64, page: u32, want: usize) -> Result<Batch> {
        let kind = media_kind(kind);
        let path = format!("{}/genre/{genre_id}", discover_path(kind));
        self.collect_from(&path, Some(kind), page.max(1), want)
    }

    /// Up to `MAX_PAGES` pages of a list, until `want` titles that aren't in
    /// the library or requested yet are collected
    fn unowned_pages(
        &self,
        path: &str,
        fallback_kind: Option<&str>,
        want: usize,
    ) -> Result<Vec<Found>> {
        Ok(self.collect_from(path, fallback_kind, 1, want)?.found)
    }

    fn collect_from(
        &self,
        path: &str,
        fallback_kind: Option<&str>,
        first_page: u32,
        want: usize,
    ) -> Result<Batch> {
        let mut batch = Batch::default();
        let mut seen = HashSet::new();
        for page_num in first_page..first_page + MAX_PAGES {
            let page: Page = match self.get(&format!("{path}?page={page_num}")) {
                Ok(page) => page,
                Err(Error::SignIn) => return Err(Error::SignIn),
                Err(e) if page_num == first_page => return Err(e),
                // What there is so far; the same page next time
                Err(_) => {
                    batch.next_page = Some(page_num);
                    return Ok(batch);
                }
            };
            let full = collect_unowned(
                page.results,
                fallback_kind,
                &mut seen,
                &mut batch.found,
                want,
            );
            let more = page_num < page.total_pages;
            batch.next_page = more.then_some(page_num + 1);
            if full || !more {
                break;
            }
        }
        Ok(batch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_lists_where_seerr_has_them() {
        assert_eq!(discover_path("movie"), "/api/v1/discover/movies");
        assert_eq!(discover_path("tv"), "/api/v1/discover/tv");
        assert_eq!(media_kind("person"), "movie");
        assert_eq!(media_kind("tv"), "tv");
    }

    #[test]
    fn reads_genres_and_genre_pages() {
        let genres: Vec<Genre> =
            serde_json::from_str(r#"[{"id":28,"name":"Action"},{"id":16,"name":"Animation"}]"#)
                .unwrap();
        assert_eq!(
            genres,
            vec![
                Genre {
                    id: 28,
                    name: "Action".into()
                },
                Genre {
                    id: 16,
                    name: "Animation".into()
                }
            ]
        );
        let page: Page = serde_json::from_str(
            r#"{"page":2,"totalPages":1001,"genre":{"id":18,"name":"Drama"},"results":[
                {"id":45789,"mediaType":"tv","name":"A Show","backdropPath":"/b.jpg",
                 "genreIds":[18,10766],"firstAirDate":"2005-09-26"}]}"#,
        )
        .unwrap();
        assert_eq!(page.total_pages, 1001);
        let show = &page.results[0];
        assert_eq!((show.title(), show.year()), ("A Show", Some("2005")));
        assert_eq!(show.genre_ids, [18, 10766]);
        assert_eq!(
            show.backdrop_url().as_deref(),
            Some("https://image.tmdb.org/t/p/w1280/b.jpg")
        );
    }

    #[test]
    fn collects_only_what_isnt_in_the_library_once_each() {
        let results: Vec<Found> = serde_json::from_str(
            r#"[
                {"id":1,"mediaType":"movie","title":"Wanted"},
                {"id":2,"mediaType":"person","name":"Someone"},
                {"id":3,"mediaType":"movie","title":"Owned","mediaInfo":{"status":5}},
                {"id":4,"mediaType":"movie","title":"Asked For","mediaInfo":{"status":1,"requests":[{"status":1}]}},
                {"id":5,"title":"No Kind"},
                {"id":1,"mediaType":"movie","title":"Wanted"},
                {"id":1,"mediaType":"tv","name":"Same Id, a Show"},
                {"id":6,"mediaType":"movie","title":"One Too Many"}
            ]"#,
        )
        .unwrap();
        let (mut seen, mut collected) = (HashSet::new(), Vec::new());
        let full = collect_unowned(results, Some("movie"), &mut seen, &mut collected, 3);
        let keys: Vec<(bool, i64)> = collected.iter().map(Found::key).collect();
        assert!(full);
        assert_eq!(keys, [(false, 1), (false, 5), (true, 1)]);
        assert_eq!(collected[1].media_type, "movie");
    }
}
