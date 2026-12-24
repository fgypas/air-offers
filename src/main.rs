//! air-offers: flight deals from Greece and Switzerland to the world, and back.
//!
//!   air-offers fetch            get today's fares into data/fares.json
//!   air-offers write [--max N] [--no-ai]
//!                               write posts about the best new deals into data/posts/
//!   air-offers build            build the site into dist/
//!   air-offers all              all three, in order

mod fares;
mod history;
mod i18n;
mod places;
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

async fn fetch() -> Res {
    let today = today();
    let set = match setting("TRAVELPAYOUTS_TOKEN", ".travelpayouts-token") {
        Some(token) => {
            let marker = setting("TRAVELPAYOUTS_MARKER", ".travelpayouts-marker");
            let mut tp = Travelpayouts::new(token, marker);
            tp.load_cities().await?;
            let (mut fares, places) = tp.fetch(today).await?;
            let mut history: History = match fs::read_to_string(HISTORY_FILE) {
                Ok(json) => serde_json::from_str(&json).map_err(|e| format!("{HISTORY_FILE}: {e}"))?,
                Err(_) => History::default(),
            };
            history.record(today, &fares);
            history.apply(&mut fares);
            fs::create_dir_all("data").map_err(|e| e.to_string())?;
            let json = serde_json::to_string_pretty(&history).map_err(|e| e.to_string())?;
            fs::write(HISTORY_FILE, json).map_err(|e| format!("{HISTORY_FILE}: {e}"))?;
            FareSet { generated_on: today, source: "travelpayouts".into(), sample: false, fares, places }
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
            }
        }
    };
    fs::create_dir_all("data").map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&set).map_err(|e| e.to_string())?;
    fs::write(FARES_FILE, json).map_err(|e| format!("{FARES_FILE}: {e}"))?;
    println!("fetch: {} fares from {} into {FARES_FILE}", set.fares.len(), set.source);
    Ok(())
}

fn load_fares() -> Res<FareSet> {
    let json = fs::read_to_string(FARES_FILE)
        .map_err(|e| format!("{FARES_FILE}: {e} (run `air-offers fetch` first)"))?;
    let set: FareSet = serde_json::from_str(&json).map_err(|e| format!("{FARES_FILE}: {e}"))?;
    for info in &set.places {
        places::register(info);
    }
    Ok(set)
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
            for info in &post.places {
                places::register(info);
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
    let pages = site::build(&set, &posts, Path::new(OUT_DIR)).map_err(|e| e.to_string())?;
    println!("build: {pages} pages from {} posts into {OUT_DIR}/", posts.len());
    Ok(())
}
