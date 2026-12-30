//! air-offers: flight deals from Greece and Switzerland to the world, and back.
//!
//!   air-offers fetch            get today's fares into data/fares.json
//!   air-offers write [--max N] [--no-ai]
//!                               write posts about the best new deals into data/posts/
//!   air-offers build            build the site into dist/
//!   air-offers all              all three, in order

mod about;
mod advisories;
mod fares;
mod history;
mod holidays;
mod i18n;
mod matches;
mod places;
mod routes;
mod site;
mod travelpayouts;
mod writer;

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use chrono::{Local, NaiveDate};

use fares::{FareProvider, FareSet, SampleProvider};
use history::History;
use travelpayouts::Travelpayouts;
use writer::{ClaudeWriter, Post, WriteError};

const FARES_FILE: &str = "data/fares.json";
const HISTORY_FILE: &str = "data/history.json";
const ADVISORIES_FILE: &str = "data/advisories.json";
const EXCLUSIONS_FILE: &str = "data/exclusions.json";
/// Every place seen so far, so route pages from the history can still be named.
const PLACES_FILE: &str = "data/places.json";
/// Games of the clubs the site follows: from OpenLigaDB, and kept by hand.
const MATCHES_FILE: &str = "data/matches.json";
const MANUAL_MATCHES_FILE: &str = "data/matches-manual.json";
const POSTS_DIR: &str = "data/posts";
const OUT_DIR: &str = "dist";

type Res<T = ()> = Result<T, String>;

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let max = args
        .iter()
        .position(|a| a == "--max")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(6);

    let result = match args.first().map(String::as_str) {
        Some("fetch") => fetch().await,
        Some("write") => write(max, flag("--no-ai")).await,
        Some("build") => build(),
        Some("all") => match fetch().await {
            Ok(()) => match write(max, flag("--no-ai")).await {
                Ok(()) => build(),
                Err(e) => Err(e),
            },
            Err(e) => Err(e),
        },
        _ => {
            eprintln!("usage: air-offers <fetch | write [--max N] [--no-ai] | build | all>");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// A setting from the environment, or else from a local file kept out of git.
fn setting(var: &str, file: &str) -> Option<String> {
    std::env::var(var)
        .ok()
        .or_else(|| fs::read_to_string(file).ok())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Countries to leave out: today's official travel warnings (or the last saved list if the
/// feed cannot be read), plus any added by hand.
async fn load_advisories(today: NaiveDate) -> Res<advisories::Advisories> {
    let mut list = load_official_advisories(today).await?;
    if let Ok(json) = fs::read_to_string(EXCLUSIONS_FILE) {
        let manual: advisories::Manual =
            serde_json::from_str(&json).map_err(|e| format!("{EXCLUSIONS_FILE}: {e}"))?;
        list.add_manual(&manual);
    }
    println!("fetch: leaving out {} countries: {:?}", list.do_not_travel.len(), list.do_not_travel);
    Ok(list)
}

async fn load_official_advisories(today: NaiveDate) -> Res<advisories::Advisories> {
    match advisories::fetch(today).await {
        Ok(a) => {
            let json = serde_json::to_string_pretty(&a).map_err(|e| e.to_string())?;
            fs::create_dir_all("data").map_err(|e| e.to_string())?;
            fs::write(ADVISORIES_FILE, json).map_err(|e| format!("{ADVISORIES_FILE}: {e}"))?;
            Ok(a)
        }
        Err(e) => {
            let saved = fs::read_to_string(ADVISORIES_FILE)
                .map_err(|_| format!("{e}, and no saved list in {ADVISORIES_FILE}"))?;
            let a: advisories::Advisories =
                serde_json::from_str(&saved).map_err(|e| format!("{ADVISORIES_FILE}: {e}"))?;
            eprintln!("fetch: {e}; using the list saved on {:?}", a.fetched_on);
            Ok(a)
        }
    }
}

async fn fetch() -> Res {
    let today = today();
    let advisories = load_advisories(today).await?;
    let games = fetch_matches(today).await?;
    let mut set = match setting("TRAVELPAYOUTS_TOKEN", ".travelpayouts-token") {
        Some(token) => {
            let marker = setting("TRAVELPAYOUTS_MARKER", ".travelpayouts-marker");
            let mut tp = Travelpayouts::new(token, marker.clone());
            tp.load_cities().await?;
            let (mut fares, mut places) = tp.fetch(today).await?;
            let (mut match_fares, match_places) = tp.fetch_matches(today, &games).await;
            for p in match_places {
                if !places.iter().any(|q| q.code == p.code) {
                    places.push(p);
                }
            }
            let mut history: History = match fs::read_to_string(HISTORY_FILE) {
                Ok(json) => serde_json::from_str(&json).map_err(|e| format!("{HISTORY_FILE}: {e}"))?,
                Err(_) => History::default(),
            };
            history.record(today, &fares);
            history.apply(&mut fares);
            history.apply(&mut match_fares);
            fs::create_dir_all("data").map_err(|e| e.to_string())?;
            let json = serde_json::to_string_pretty(&history).map_err(|e| e.to_string())?;
            fs::write(HISTORY_FILE, json).map_err(|e| format!("{HISTORY_FILE}: {e}"))?;
            FareSet {
                generated_on: today,
                source: "travelpayouts".into(),
                sample: false,
                fares,
                places,
                match_fares,
                marker,
                excluded_countries: Default::default(),
            }
        }
        None => {
            let provider = SampleProvider;
            let fares = provider.fetch(today)?;
            FareSet {
                generated_on: today,
                source: provider.name().into(),
                sample: provider.is_sample(),
                fares,
                places: Vec::new(),
                match_fares: Vec::new(),
                marker: None,
                excluded_countries: Default::default(),
            }
        }
    };
    // Leave out destinations under a "Do Not Travel" advisory.
    let before = set.fares.len();
    set.fares.retain(|f| !advisories.excludes(places::get(&f.destination).country()));
    set.match_fares.retain(|f| !advisories.excludes(places::get(&f.destination).country()));
    // The places of excluded fares stay listed, so posts saved before a country was
    // excluded can still be recognised and hidden.
    save_places(&set.places)?;
    set.excluded_countries = advisories.do_not_travel.clone();
    if before > set.fares.len() {
        println!("fetch: left out {} fares to Do Not Travel countries", before - set.fares.len());
    }
    fs::create_dir_all("data").map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&set).map_err(|e| e.to_string())?;
    fs::write(FARES_FILE, json).map_err(|e| format!("{FARES_FILE}: {e}"))?;
    println!("fetch: {} fares from {} into {FARES_FILE}", set.fares.len(), set.source);
    Ok(())
}

fn load_match_file(path: &str) -> Res<matches::MatchFile> {
    match fs::read_to_string(path) {
        Ok(json) => serde_json::from_str(&json).map_err(|e| format!("{path}: {e}")),
        Err(_) => Ok(matches::MatchFile::default()),
    }
}

/// Every saved game: the fetched ones, then those kept by hand.
fn load_matches() -> Res<Vec<matches::Match>> {
    let mut all = load_match_file(MATCHES_FILE)?.matches;
    all.extend(load_match_file(MANUAL_MATCHES_FILE)?.matches);
    Ok(all)
}

/// Updates the saved games and returns them all. The hand-kept list needs new games once the
/// last one has been played.
async fn fetch_matches(today: NaiveDate) -> Res<Vec<matches::Match>> {
    let file = matches::fetch(today, &load_match_file(MATCHES_FILE)?).await;
    let json = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    fs::create_dir_all("data").map_err(|e| e.to_string())?;
    fs::write(MATCHES_FILE, json).map_err(|e| format!("{MATCHES_FILE}: {e}"))?;
    load_matches()
}

fn load_fares() -> Res<FareSet> {
    let json = fs::read_to_string(FARES_FILE)
        .map_err(|e| format!("{FARES_FILE}: {e} (run `air-offers fetch` first)"))?;
    let set: FareSet = serde_json::from_str(&json).map_err(|e| format!("{FARES_FILE}: {e}"))?;
    for info in &set.places {
        places::register(info);
    }
    for info in &load_places()? {
        places::register(info);
    }
    Ok(set)
}

fn load_places() -> Res<Vec<places::PlaceInfo>> {
    match fs::read_to_string(PLACES_FILE) {
        Ok(json) => serde_json::from_str(&json).map_err(|e| format!("{PLACES_FILE}: {e}")),
        Err(_) => Ok(Vec::new()),
    }
}

/// Adds today's places to the saved list, newest details first.
fn save_places(today: &[places::PlaceInfo]) -> Res {
    let mut all: std::collections::BTreeMap<String, places::PlaceInfo> =
        load_places()?.into_iter().map(|p| (p.code.clone(), p)).collect();
    for p in today {
        all.insert(p.code.clone(), p.clone());
    }
    let list: Vec<_> = all.into_values().collect();
    fs::create_dir_all("data").map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?;
    fs::write(PLACES_FILE, json).map_err(|e| format!("{PLACES_FILE}: {e}"))
}

fn load_posts() -> Res<Vec<Post>> {
    let dir = Path::new(POSTS_DIR);
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut posts = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|x| x == "json") {
            let json = fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let post: Post = serde_json::from_str(&json).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut post = post;
            for info in &post.places {
                places::register(info);
            }
            // Template posts are rewritten with the current templates, so improvements to
            // them reach older posts too. Posts written by Claude are kept as they are.
            if !post.by_ai() {
                post.texts = writer::template_texts(&post.fare);
            }
            posts.push(post);
        }
    }
    Ok(posts)
}

async fn write(max: usize, no_ai: bool) -> Res {
    let set = load_fares()?;
    let posted: HashSet<String> = load_posts()?.into_iter().map(|p| p.fare.id).collect();
    let deals = fares::pick_deals(&set.fares, &posted, max);
    if deals.is_empty() {
        println!("write: no new deals");
        return Ok(());
    }

    let mut claude = if no_ai {
        None
    } else {
        match ClaudeWriter::from_env() {
            Ok(w) => Some(w),
            Err(e) => {
                eprintln!(
                    "write: no Claude client ({e}); writing template posts instead."
                );
                None
            }
        }
    };

    fs::create_dir_all(POSTS_DIR).map_err(|e| e.to_string())?;
    let today = today();
    let (mut written, mut failed) = (0, 0);
    for fare in deals {
        let ai = match &claude {
            Some(w) => match w.write(fare).await {
                Ok(texts) => Some(texts),
                Err(WriteError::NoCredentials) => {
                    eprintln!(
                        "write: no Claude credentials; writing template posts instead.\n       \
                         To use Claude: run `ant auth login`, or set ANTHROPIC_API_KEY."
                    );
                    claude = None;
                    None
                }
                Err(WriteError::Other(e)) => {
                    eprintln!("write: {}: {e}", fare.id);
                    failed += 1;
                    continue;
                }
            },
            None => None,
        };
        let (texts, by) = match ai {
            Some(texts) => (texts, writer::MODEL.to_string()),
            None => (writer::template_texts(fare), "template".to_string()),
        };
        let post = Post {
            id: writer::post_id(fare, today),
            written_on: today,
            written_by: by,
            fare: fare.clone(),
            texts,
            places: [&fare.origin, &fare.destination].map(|c| places::get(c).info()).to_vec(),
        };
        let path = format!("{POSTS_DIR}/{}.json", post.id);
        let json = serde_json::to_string_pretty(&post).map_err(|e| e.to_string())?;
        fs::write(&path, json).map_err(|e| format!("{path}: {e}"))?;
        println!("write: {path} ({}, −{}%)", post.written_by, fare.discount_pct());
        written += 1;
    }
    if written == 0 && failed > 0 {
        return Err(format!("all {failed} posts failed"));
    }
    Ok(())
}

fn build() -> Res {
    let set = load_fares()?;
    let posts = load_posts()?;
    let history: History = match fs::read_to_string(HISTORY_FILE) {
        Ok(json) => serde_json::from_str(&json).map_err(|e| format!("{HISTORY_FILE}: {e}"))?,
        Err(_) => History::default(),
    };
    let pages = site::build(&set, &posts, &history, &load_matches()?, Path::new(OUT_DIR)).map_err(|e| e.to_string())?;
    println!("build: {pages} pages from {} posts into {OUT_DIR}/", posts.len());
    Ok(())
}
