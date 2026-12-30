//! Builds the static site: one folder per language, with the offers, a page per post and
//! the deal finder.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use crate::fares::{Fare, FareSet};
use crate::i18n::{self, fmt_date, fmt_range, fmt_eur, stops_text, t, Lang};
use crate::places::{self, Group, OriginKind, PLACES};
use crate::about;
use crate::history::History;
use crate::holidays;
use crate::matches::{self, Match};
use crate::routes::{self, Route};
use crate::writer::Post;
use std::collections::BTreeMap;

/// The site's public address, without a trailing slash: SITE_URL, or air-offers.com.
pub fn site_url() -> &'static str {
    static URL: OnceLock<String> = OnceLock::new();
    URL.get_or_init(|| {
        std::env::var("SITE_URL")
            .ok()
            .filter(|u| !u.trim().is_empty())
            .map(|u| u.trim().trim_end_matches('/').to_string())
            .unwrap_or_else(|| "https://air-offers.com".to_string())
    })
}

/// The Travelpayouts site script, as their account gives it: it verifies the site and
/// tracks affiliate links. Goes into every page's <head>.
/// Google AdSense, publisher ca-pub-5441764367815214. Ads are placed by Auto ads, set up in
/// the AdSense dashboard, which also runs the consent message for EU, UK and Swiss visitors.
const ADSENSE_SCRIPT: &str = r#"<script async src="https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js?client=ca-pub-5441764367815214"
     crossorigin="anonymous"></script>"#;

/// ads.txt: declares Google as authorised to sell ads on the site.
const ADS_TXT: &str = "google.com, pub-5441764367815214, DIRECT, f08c47fec0942fa0\n";

const TRAVELPAYOUTS_SCRIPT: &str = r#"<script nowprocket data-noptimize="1" data-cfasync="false" data-wpfc-render="false" seraph-accel-crit="1" data-no-defer="1" data-cmp-ab="2">
  (function () {
      var script = document.createElement("script");
      script.async = 1;
      script.setAttribute("data-cmp-ab","2");
      script.src = 'https://emrldtp.cc/NjI0MjE0.js?t=624214';
      document.head.appendChild(script);
  })();
</script>"#;

/// How many offers the home page lists.
const HOME_LIMIT: usize = 30;
/// How many offers each feed carries.
const FEED_LIMIT: usize = 50;

const FAVICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><circle cx="32" cy="32" r="32" fill="#0d5eaf"/><path fill="white" d="M51 28.5 36 26 26 10h-5l5 16-11 1.5-4-5H7l3 9.5-3 9.5h4l4-5L26 38l-5 16h5l10-16 15-2.5c2.5-.4 2.5-6.6 0-7Z"/><circle cx="50" cy="50" r="9" fill="#d52b1e"/><path fill="white" d="M48.5 44h3v4.5H56v3h-4.5V56h-3v-4.5H44v-3h4.5Z"/></svg>"##;

const STYLE: &str = include_str!("../assets/style.css");
const SITE_JS: &str = include_str!("../assets/site.js");
const FINDER_JS: &str = include_str!("../assets/finder.js");
const SERVICE_WORKER: &str = include_str!("../assets/sw.js");
/// App icons, served from the root like the favicon.
const ICONS: [(&str, &[u8]); 4] = [
    ("icon-192.png", include_bytes!("../assets/icons/icon-192.png")),
    ("icon-512.png", include_bytes!("../assets/icons/icon-512.png")),
    ("maskable-512.png", include_bytes!("../assets/icons/maskable-512.png")),
    ("apple-touch-icon.png", include_bytes!("../assets/icons/apple-touch-icon.png")),
];

/// A short fingerprint of the stylesheet and scripts, added to their links, so a page always
/// loads the versions it was built with rather than an older copy from the browser's cache.
fn asset_version() -> String {
    // FNV-1a: stable across builds and Rust versions.
    let mut h: u32 = 0x811c_9dc5;
    for b in [STYLE, SITE_JS, FINDER_JS, SERVICE_WORKER].concat().bytes() {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

pub fn build(fares: &FareSet, all_posts: &[Post], history: &History, games: &[Match], out: &Path) -> std::io::Result<usize> {
    let posts = all_posts;
    let routes = routes::collect(fares, history);
    if out.exists() {
        fs::remove_dir_all(out)?;
    }
    fs::create_dir_all(out.join("assets"))?;
    fs::write(out.join("assets/style.css"), STYLE)?;
    fs::write(out.join("assets/site.js"), SITE_JS)?;
    fs::write(out.join("assets/finder.js"), FINDER_JS)?;
    fs::write(out.join("index.html"), language_chooser())?;
    fs::write(out.join("favicon.svg"), FAVICON)?;
    for (name, bytes) in ICONS {
        fs::write(out.join(name), bytes)?;
    }
    // At the root, so it covers every page.
    fs::write(out.join("sw.js"), SERVICE_WORKER.replace("__VERSION__", &asset_version()))?;
    fs::write(out.join("404.html"), not_found_page())?;
    fs::write(
        out.join("robots.txt"),
        format!("User-agent: *\nAllow: /\nSitemap: {}/sitemap.xml\n", site_url()),
    )?;
    fs::write(out.join("ads.txt"), ADS_TXT)?;
    // Not a Jekyll site: serve the files as they are.
    fs::write(out.join(".nojekyll"), "")?;
    write_finder_data(fares, out)?;

    // Posts to countries now under a "Do Not Travel" advisory are not published.
    let excluded = |p: &&Post| {
        fares.excluded_countries.contains(places::get(&p.fare.destination).country())
    };
    let posts: Vec<&Post> = posts.iter().filter(|p| !excluded(p)).collect();
    // Newest first; offers that have already departed drop off the list.
    let mut listed: Vec<&Post> = posts
        .iter()
        .copied()
        .filter(|p| p.fare.depart > fares.generated_on)
        .collect();
    listed.sort_by(|a, b| {
        b.written_on
            .cmp(&a.written_on)
            .then(b.fare.discount_pct().cmp(&a.fare.discount_pct()))
    });

    let mut pages = 1;
    let mut sitemap = vec![String::new()];
    for lang in Lang::ALL {
        let dir = out.join(lang.code());
        fs::create_dir_all(dir.join("offers"))?;
        fs::create_dir_all(dir.join("flights"))?;
        fs::create_dir_all(dir.join("from"))?;
        let home = &listed[..listed.len().min(HOME_LIMIT)];
        fs::write(dir.join("index.html"), home_page(lang, fares, home, &routes, games))?;
        fs::write(dir.join("finder.html"), finder_page(lang, fares))?;
        fs::write(dir.join("manifest.webmanifest"), manifest(lang))?;
        fs::write(dir.join("offline.html"), offline_page(lang, fares))?;
        fs::write(dir.join("about.html"), about::about_page(lang, fares))?;
        sitemap.push(format!("{}/about.html", lang.code()));
        pages += 1;
        for greece in [false, true] {
            let (rel, html) = holidays::holiday_page(lang, fares, greece);
            fs::write(dir.join(rel), html)?;
            sitemap.push(format!("{}/{rel}", lang.code()));
            pages += 1;
        }
        fs::create_dir_all(dir.join("teams"))?;
        for p in matches::pages(lang, fares, games) {
            fs::write(dir.join(&p.rel), p.html)?;
            if p.listed {
                sitemap.push(format!("{}/{}", lang.code(), p.rel));
            }
            pages += 1;
        }
        fs::write(dir.join("feed.xml"), feed(lang, &listed[..listed.len().min(FEED_LIMIT)]))?;
        sitemap.push(format!("{}/index.html", lang.code()));
        sitemap.push(format!("{}/finder.html", lang.code()));
        pages += 2;
        for post in &posts {
            let rel = format!("offers/{}.html", post.id);
            fs::write(dir.join(&rel), post_page(lang, fares, post, &rel, &routes))?;
            pages += 1;
        }
        for route in routes.values() {
            let (rel, html) = routes::route_page(lang, fares, &routes, route);
            fs::write(dir.join(&rel), html)?;
            // Routes with no fares today keep their page, so links to it still work,
            // but are not offered to search engines until they have fares again.
            if route.cheapest().is_some() {
                sitemap.push(format!("{}/{rel}", lang.code()));
            }
            pages += 1;
        }
        for hub in routes::hubs() {
            if let Some((rel, html)) = routes::hub_page(lang, fares, &routes, hub, games) {
                fs::write(dir.join(&rel), html)?;
                sitemap.push(format!("{}/{rel}", lang.code()));
                pages += 1;
            }
        }
        for post in &listed {
            sitemap.push(format!("{}/offers/{}.html", lang.code(), post.id));
        }
    }
    let urls: String = sitemap
        .iter()
        .map(|rel| format!("  <url><loc>{}/{}</loc></url>\n", site_url(), esc(rel)))
        .collect();
    fs::write(
        out.join("sitemap.xml"),
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{urls}</urlset>\n"),
    )?;
    Ok(pages)
}

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// JSON that is safe inside a <script> element.
fn script_json(value: &serde_json::Value) -> String {
    value.to_string().replace("</", "<\\/")
}

/// The page frame. `rel` is the page's path inside its language folder.
pub fn page(lang: Lang, fares: &FareSet, rel: &str, title: &str, description: &str, body: &str) -> String {
    let v = asset_version();
    let root = "../".repeat(rel.matches('/').count() + 1);
    let code = lang.code();
    let site = site_url();
    let mut alternates = String::new();
    let mut switcher = String::new();
    for other in Lang::ALL {
        let o = other.code();
        let _ = write!(alternates, r#"<link rel="alternate" hreflang="{o}" href="{site}/{o}/{rel}">"#);
        let current = if other == lang { r#" aria-current="true""# } else { "" };
        let _ = write!(
            switcher,
            r#"<a href="{root}{o}/{rel}" hreflang="{o}" lang="{o}" data-lang="{o}"{current}>{}</a>"#,
            o.to_uppercase()
        );
    }
    let banner = if fares.sample {
        format!(r#"<div class="banner" role="note">{}</div>"#, esc(t(lang, "sample_banner")))
    } else {
        String::new()
    };
    let updated = t(lang, "updated").replace("{d}", &fmt_date(lang, fares.generated_on));
    format!(
        r#"<!DOCTYPE html>
<html lang="{code}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} · Air Offers</title>
<meta name="description" content="{description}">
<link rel="canonical" href="{site}/{code}/{rel}">
{alternates}
<link rel="alternate" hreflang="x-default" href="{site}/">
<link rel="alternate" type="application/rss+xml" title="Air Offers ({code})" href="{root}{code}/feed.xml">
<link rel="icon" href="{root}favicon.svg" type="image/svg+xml">
<link rel="manifest" href="{root}{code}/manifest.webmanifest">
<link rel="apple-touch-icon" href="{root}apple-touch-icon.png">
<meta name="theme-color" content="rgb(251,248,243)" media="(prefers-color-scheme: light)">
<meta name="theme-color" content="rgb(11,18,32)" media="(prefers-color-scheme: dark)">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Air Offers">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{description}">
<meta property="og:url" content="{site}/{code}/{rel}">
<meta property="og:locale" content="{locale}">
<link rel="stylesheet" href="{root}assets/style.css?v={v}">
{TRAVELPAYOUTS_SCRIPT}
<meta name="google-adsense-account" content="ca-pub-5441764367815214">
{ADSENSE_SCRIPT}
</head>
<body>
<header class="top">
  <a class="brand" href="{root}{code}/index.html"><svg class="logo" viewBox="0 0 64 64" aria-hidden="true"><circle cx="32" cy="32" r="32" fill="currentColor"/><path fill="white" d="M51 28.5 36 26 26 10h-5l5 16-11 1.5-4-5H7l3 9.5-3 9.5h4l4-5L26 38l-5 16h5l10-16 15-2.5c2.5-.4 2.5-6.6 0-7Z"/></svg>air-offers<span>.com</span></a>
  <nav>
    <a href="{root}{code}/index.html">{offers}</a>
    <a href="{root}{code}/finder.html">{finder}</a>
    <a href="{root}{code}/{hol_page}">{hol}</a>
    <a href="{root}{code}/match-trips.html">{matches}</a>
    <a href="{root}{code}/about.html">{about}</a>
  </nav>
  <div class="langs">{switcher}</div>
</header>
{banner}
<div class="offline-bar" role="status">{offline_bar}</div>
<main>
{body}
</main>
<footer>
  <div class="foot">
    <a class="brand" href="{root}{code}/index.html"><svg class="logo" viewBox="0 0 64 64" aria-hidden="true"><circle cx="32" cy="32" r="32" fill="currentColor"/><path fill="white" d="M51 28.5 36 26 26 10h-5l5 16-11 1.5-4-5H7l3 9.5-3 9.5h4l4-5L26 38l-5 16h5l10-16 15-2.5c2.5-.4 2.5-6.6 0-7Z"/></svg>air-offers<span>.com</span></a>
    <nav><a href="{root}{code}/index.html">{offers}</a><a href="{root}{code}/finder.html">{finder}</a><a href="{root}{code}/{hol_page}">{hol}</a><a href="{root}{code}/match-trips.html">{matches}</a><a href="{root}{code}/about.html">{about}</a></nav>
  </div>
  <p class="foot-trust">{trust_only} {trust_pay}</p>
  <p><button id="install" class="button light" type="button" hidden>{install}</button></p>
  <p>{footer} · {updated}</p>
  <p class="small">{advisory}</p>
</footer>
<script src="{root}assets/site.js?v={v}"></script>
</body>
</html>
"#,
        title = esc(title),
        description = esc(description),
        offers = esc(t(lang, "nav_offers")),
        finder = esc(t(lang, "nav_finder")),
        hol = esc(t(lang, "nav_holidays")),
        hol_page = holidays::default_page(lang),
        matches = esc(t(lang, "nav_matches")),
        about = esc(t(lang, "nav_about")),
        trust_only = esc(t(lang, "trust_only")),
        trust_pay = esc(t(lang, "trust_pay")),
        footer = esc(t(lang, "footer")),
        updated = esc(&updated),
        install = esc(t(lang, "install_app")),
        offline_bar = esc(&t(lang, "offline_bar").replace("{d}", &fmt_date(lang, fares.generated_on))),
        locale = lang.locale(),
        advisory = advisory_note(lang),
    )
}

/// Whose clubs the home page follows abroad: those of the country a language is mostly read in.
fn home_clubs(lang: Lang) -> &'static [&'static str] {
    match lang {
        Lang::El => &["GR"],
        Lang::En => &["GR", "CH"],
        _ => &["CH"],
    }
}

/// The footer line about destinations left out, with a link to the source.
fn advisory_note(lang: Lang) -> String {
    format!(
        r#"{} <a href="https://www.auswaertiges-amt.de/de/ReiseUndSicherheit/reise-und-sicherheitshinweise" rel="noopener">auswaertiges-amt.de</a>"#,
        esc(t(lang, "excluded_note"))
    )
}

fn route(lang: Lang, fare: &Fare) -> String {
    format!(
        "{} → {}",
        esc(places::get(&fare.origin).name(lang)),
        esc(places::get(&fare.destination).name(lang))
    )
}

fn home_page(lang: Lang, fares: &FareSet, posts: &[&Post], routes: &BTreeMap<String, Route>, games: &[Match]) -> String {
    let mut body = format!(
        r#"<section class="hero">
  <svg class="hero-art" viewBox="0 0 400 220" aria-hidden="true">
    <circle cx="320" cy="70" r="46" fill="rgb(255,209,102)" opacity=".9"/>
    <path d="M10 200 C 120 40, 260 20, 390 120" fill="none" stroke="white" stroke-width="2.5" stroke-dasharray="2 9" stroke-linecap="round" opacity=".7"/>
    <path transform="translate(262 52) rotate(28) scale(.7)" fill="white" d="M51 28.5 36 26 26 10h-5l5 16-11 1.5-4-5H7l3 9.5-3 9.5h4l4-5L26 38l-5 16h5l10-16 15-2.5c2.5-.4 2.5-6.6 0-7Z"/>
  </svg>
  <div class="hero-text">
    <h1>{tagline}</h1>
    <p class="hero-stats">{n_fares} · {updated}</p>
    <a class="button light" href="finder.html">{find_more} →</a>
  </div>
  <div class="hero-hubs">
    <p>{from_airport}</p>
    {hubs}
  </div>
</section>
{trust}
{away}
<h2 class="section">{latest}</h2>
"#,
        away = matches::away_links(lang, fares, games, home_clubs(lang), None, ""),
        trust = trust_strip(lang),
        n_fares = esc(&t(lang, "results").replace("{n}", &fares.fares.len().to_string())),
        updated = esc(&t(lang, "updated").replace("{d}", &fmt_date(lang, fares.generated_on))),
        from_airport = esc(t(lang, "from_airport")),
        hubs = routes::hub_links(lang, routes),
        tagline = esc(t(lang, "tagline")),
        find_more = esc(t(lang, "find_more")),
        latest = esc(t(lang, "latest")),
    );
    if posts.is_empty() {
        let _ = write!(body, r#"<p class="empty">{}</p>"#, esc(t(lang, "no_posts")));
    } else {
        body.push_str(r#"<div class="cards">"#);
        for post in posts {
            let text = post.texts.get(lang);
            let (o, d) = (places::get(&post.fare.origin), places::get(&post.fare.destination));
            let _ = write!(
                body,
                r#"
<a class="card post" href="offers/{id}.html">
  <div class="ticket g-{group}">
    <div class="codes"><span>{oc}</span><i></i><span>{dc}</span></div>
    <div class="cities">{oname} → {dname}</div>
    <span class="badge">−{disc}%</span>
  </div>
  <div class="post-body">
    <h3>{title}</h3>
    <p>{summary}</p>
    <div class="price-row"><span class="price">{price}</span><s class="was">{was}</s></div>
    <div class="when">{when}</div>
  </div>
</a>"#,
                id = esc(&post.id),
                group = d.group.key(),
                oc = esc(o.code),
                dc = esc(d.code),
                oname = esc(o.name(lang)),
                dname = esc(d.name(lang)),
                title = esc(&text.title),
                summary = esc(&text.summary),
                price = esc(&fmt_eur(lang, post.fare.price_eur)),
                was = esc(&fmt_eur(lang, post.fare.typical_eur)),
                when = esc(&fmt_range(lang, post.fare.depart, post.fare.return_date)),
                disc = post.fare.discount_pct(),
            );
        }
        body.push_str("\n</div>");
    }
    page(lang, fares, "index.html", t(lang, "nav_offers"), t(lang, "tagline"), &body)
}

fn post_page(lang: Lang, fares: &FareSet, post: &Post, rel: &str, routes: &BTreeMap<String, Route>) -> String {
    let text = post.texts.get(lang);
    let fare = &post.fare;
    let booking = match &fare.booking_url {
        Some(url) => format!(
            r#"<a class="button block" href="{}" rel="nofollow sponsored noopener" target="_blank">{}</a>"#,
            esc(url),
            esc(t(lang, "book"))
        ),
        None => format!(r#"<p class="muted">{}</p>"#, esc(t(lang, "not_bookable"))),
    };
    let paragraphs: String = text
        .paragraphs
        .iter()
        .filter(|p| !p.trim().is_empty())
        .map(|p| format!("<p>{}</p>\n", esc(p)))
        .collect();
    let ai_note = if post.by_ai() {
        format!(r#"<p class="muted small">{}</p>"#, esc(t(lang, "written_ai")))
    } else {
        String::new()
    };
    let body = format!(
        r#"<article class="post-page">
<p class="crumbs"><a href="../index.html">← {all}</a></p>
<h1>{title}</h1>
<p class="lead">{summary}</p>
<div class="farebox">
  <div class="ticket g-{group}">
    <div class="codes"><span>{oc}</span><i></i><span>{dc}</span></div>
    <div class="cities">{route}</div>
    <span class="badge">−{disc}%</span>
  </div>
  <div class="farebox-body">
  <div class="price-row"><span class="price big">{price}</span><s class="was">{was}</s></div>
  <div class="muted">{round_trip} · {usually}</div>
  <dl>
    <dt>{l_dep}</dt><dd>{dep}</dd>
    <dt>{l_ret}</dt><dd>{ret}</dd>
    <dt>{l_air}</dt><dd>{airline}</dd>
    <dt>✈</dt><dd>{stops}</dd>
  </dl>
  {hol_note}
  {booking}
  <p class="book-note">{book_note}</p>
  </div>
</div>
{paragraphs}{ai_note}
{more}
</article>"#,
        more = more_dates(lang, post, routes),
        book_note = esc(t(lang, "book_note")),
        hol_note = holidays::fare_note(lang, fare),
        all = esc(t(lang, "all_offers")),
        title = esc(&text.title),
        summary = esc(&text.summary),
        route = route(lang, fare),
        group = places::get(&fare.destination).group.key(),
        oc = esc(&fare.origin),
        dc = esc(&fare.destination),
        was = esc(&fmt_eur(lang, fare.typical_eur)),
        price = esc(&fmt_eur(lang, fare.price_eur)),
        disc = fare.discount_pct(),
        round_trip = esc(t(lang, "round_trip")),
        usually = esc(&t(lang, "usually").replace("{p}", &fmt_eur(lang, fare.typical_eur))),
        l_dep = esc(t(lang, "depart")),
        dep = esc(&fmt_date(lang, fare.depart)),
        l_ret = esc(t(lang, "return")),
        ret = esc(&fmt_date(lang, fare.return_date)),
        l_air = esc(t(lang, "airline")),
        airline = esc(&fare.airline),
        stops = esc(&stops_text(lang, fare.stops)),
    );
    page(lang, fares, rel, &text.title, &text.summary, &body)
}

fn group_label(lang: Lang, group: Group) -> &'static str {
    t(lang, &format!("grp_{}", group.key()))
}

fn finder_page(lang: Lang, fares: &FareSet) -> String {
    let v = asset_version();
    // "From": home airports first, by country, then the world airports.
    let mut from = format!(r#"<option value="">{}</option>"#, esc(t(lang, "any_airport")));
    let origin_groups = [
        (t(lang, "grp_gr"), Some(Group::Greece)),
        (t(lang, "grp_ch"), Some(Group::Switzerland)),
        (t(lang, "grp_world"), None),
    ];
    for (label, group) in origin_groups {
        let _ = write!(from, r#"<optgroup label="{}">"#, esc(label));
        for p in PLACES.iter().filter(|p| match group {
            Some(g) => p.origin == OriginKind::Home && p.group == g,
            None => p.origin == OriginKind::World,
        }) {
            let selected = if p.code == lang.default_origin() { " selected" } else { "" };
            let _ = write!(from, r#"<option value="{c}"{selected}>{} ({c})</option>"#, esc(p.name(lang)), c = p.code);
        }
        from.push_str("</optgroup>");
    }

    // Every place the current fares use.
    let mut used: Vec<&'static places::Place> = fares
        .fares
        .iter()
        .filter(|f| f.depart > fares.generated_on)
        .flat_map(|f| [f.origin.as_str(), f.destination.as_str()])
        .filter_map(places::find)
        .collect();
    used.sort_by_key(|p| p.code);
    used.dedup_by_key(|p| p.code);
    let destinations: Vec<&str> = fares.fares.iter().map(|f| f.destination.as_str()).collect();

    // "To": anywhere, a region, or one city.
    let groups: Vec<Group> = Group::ALL
        .into_iter()
        .filter(|g| used.iter().any(|p| p.group == *g && destinations.contains(&p.code)))
        .collect();
    let mut to = format!(r#"<option value="">{}</option><optgroup label="—">"#, esc(t(lang, "anywhere")));
    for &g in &groups {
        let _ = write!(to, r#"<option value="g:{}">{}</option>"#, g.key(), esc(group_label(lang, g)));
    }
    to.push_str("</optgroup>");
    for &g in &groups {
        let _ = write!(to, r#"<optgroup label="{}">"#, esc(group_label(lang, g)));
        let mut cities: Vec<_> = used
            .iter()
            .filter(|p| p.group == g && destinations.contains(&p.code))
            .collect();
        cities.sort_by_key(|p| p.name(lang));
        for p in cities {
            let _ = write!(to, r#"<option value="{c}">{} ({c})</option>"#, esc(p.name(lang)), c = p.code);
        }
        to.push_str("</optgroup>");
    }

    let sorts = ["sort_price", "sort_discount", "sort_date"]
        .map(|k| format!(r#"<option value="{}">{}</option>"#, &k[5..], esc(t(lang, k))))
        .concat();

    let holiday_names: serde_json::Map<_, _> =
        holidays::NAMES.iter().map(|(k, n)| (k.to_string(), n[lang.index()].into())).collect();
    let mut canton_list: Vec<_> = holidays::CANTONS.iter().map(|(c, n)| (n[lang.index()], *c)).collect();
    canton_list.sort();
    let cantons: String = canton_list
        .iter()
        .map(|(n, c)| format!(r#"<option value="{c}">{} ({c})</option>"#, esc(n)))
        .collect();
    let data = serde_json::json!({
        "lang": lang.code(),
        "holidays": holiday_names,
        "strings": i18n::all_strings(lang),
    });

    let body = format!(
        r#"<h1>{title}</h1>
<p class="lead">{intro}</p>
<form id="finder" class="finder" onsubmit="return false">
  <label>{l_from}<select name="from">{from}</select></label>
  <label>{l_to}<select name="to">{to}</select></label>
  <label>{l_max} <output name="maxOut"></output><input type="range" name="max" min="30" max="1500" step="10" value="1500"></label>
  <label>{l_month}<select name="month"><option value="">{any_month}</option></select></label>
  <label>{l_time}<select name="time"><option value="">{time_any}</option><option value="public">{time_public}</option><option value="school">{time_school}</option></select></label>
  <label>{l_canton}<select name="canton"><option value="">{canton_auto}</option>{cantons}</select></label>
  <label>{l_sort}<select name="sort">{sorts}</select></label>
  <label class="check"><input type="checkbox" name="direct"> {direct}</label>
</form>
{note}
<p id="count" class="muted" aria-live="polite"></p>
<div id="results" class="cards"></div>
<script type="application/json" id="finder-data">{data}</script>
<script src="../assets/finder.js?v={v}"></script>"#,
        title = esc(t(lang, "nav_finder")),
        intro = esc(t(lang, "finder_intro")),
        note = trust_note(lang, "about.html"),
        l_from = esc(t(lang, "from")),
        l_to = esc(t(lang, "to")),
        l_max = esc(t(lang, "max_price")),
        l_month = esc(t(lang, "month")),
        any_month = esc(t(lang, "any_month")),
        l_time = esc(t(lang, "time_off")),
        time_any = esc(t(lang, "time_any")),
        time_public = esc(t(lang, "time_public")),
        time_school = esc(t(lang, "time_school")),
        l_canton = esc(t(lang, "canton")),
        canton_auto = esc(t(lang, "canton_auto")),
        l_sort = esc(t(lang, "sort")),
        direct = esc(t(lang, "direct_only")),
        data = script_json(&data),
    );
    page(lang, fares, "finder.html", t(lang, "nav_finder"), t(lang, "finder_intro"), &body)
}

/// The web app manifest: what makes the site installable. All languages share one app id.
fn manifest(lang: Lang) -> String {
    let icon = |src: &str, size: u32, purpose: &str| {
        serde_json::json!({ "src": format!("/{src}"), "sizes": format!("{size}x{size}"), "type": "image/png", "purpose": purpose })
    };
    serde_json::json!({
        "id": "/",
        "name": "Air Offers",
        "short_name": "Air Offers",
        "description": t(lang, "tagline"),
        "lang": lang.code(),
        "start_url": format!("/{}/index.html", lang.code()),
        "scope": "/",
        "display": "standalone",
        "background_color": "#fbf8f3",
        "theme_color": "#fbf8f3",
        "icons": [icon("icon-192.png", 192, "any"), icon("icon-512.png", 512, "any"), icon("maskable-512.png", 512, "maskable")],
    })
    .to_string()
}

/// Shown by the service worker for a page that is not saved on the device. Not for search.
fn offline_page(lang: Lang, fares: &FareSet) -> String {
    let title = t(lang, "offline_title");
    let text = t(lang, "offline_text");
    let body = format!(
        r#"<h1>{}</h1>
<p class="lead">{}</p>
<p><a class="button" href="index.html">{}</a></p>"#,
        esc(title),
        esc(text),
        esc(t(lang, "nav_offers")),
    );
    page(lang, fares, "offline.html", title, text, &body)
        .replacen("<head>", "<head>\n<meta name=\"robots\" content=\"noindex\">", 1)
}

fn language_chooser() -> String {
    let v = asset_version();
    let links: String = Lang::ALL
        .iter()
        .map(|l| {
            format!(
                r#"<a class="card" href="{c}/index.html" lang="{c}" data-lang="{c}"><b>{}</b><span>{}</span></a>"#,
                l.native_name(),
                esc(t(*l, "tagline")),
                c = l.code()
            )
        })
        .collect();
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Air Offers</title>
<link rel="icon" href="favicon.svg" type="image/svg+xml">
<link rel="stylesheet" href="assets/style.css?v={v}">
{TRAVELPAYOUTS_SCRIPT}
<meta name="google-adsense-account" content="ca-pub-5441764367815214">
{ADSENSE_SCRIPT}
<script>
  (function () {{
    var langs = ["el", "de", "fr", "it", "en"];
    var saved = null;
    try {{ saved = localStorage.getItem("lang"); }} catch (e) {{}}
    var wanted = (navigator.languages || [navigator.language || ""]).map(function (l) {{ return l.slice(0, 2); }});
    var lang = langs.indexOf(saved) >= 0 ? saved : wanted.filter(function (l) {{ return langs.indexOf(l) >= 0; }})[0];
    if (lang) location.replace(lang + "/index.html");
  }})();
</script>
</head>
<body>
<header class="top"><span class="brand">air-offers<span>.com</span></span></header>
<main>
<h1>{choose}</h1>
<div class="cards">{links}</div>
</main>
<script src="assets/site.js?v={v}"></script>
</body>
</html>
"#,
        choose = Lang::ALL.map(|l| t(l, "choose_lang")).join(" · "),
    )
}

/// An RSS feed of the newest offers in one language.
fn feed(lang: Lang, posts: &[&Post]) -> String {
    let site = site_url();
    let code = lang.code();
    let items: String = posts
        .iter()
        .map(|post| {
            let text = post.texts.get(lang);
            let url = format!("{site}/{code}/offers/{}.html", post.id);
            let date = post
                .written_on
                .and_hms_opt(6, 0, 0)
                .map(|d| d.and_utc().to_rfc2822())
                .unwrap_or_default();
            format!(
                "<item><title>{}</title><link>{url}</link><guid>{url}</guid><pubDate>{date}</pubDate><description>{}</description></item>\n",
                esc(&text.title),
                esc(&text.summary),
                url = esc(&url),
            )
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\"><channel>\n<title>Air Offers</title>\n<link>{site}/{code}/index.html</link>\n<description>{}</description>\n<language>{code}</language>\n{items}</channel></rss>\n",
        esc(t(lang, "tagline")),
    )
}

/// GitHub Pages serves this for any missing path, so it uses absolute links and inline style.
fn not_found_page() -> String {
    let site = site_url();
    let links: String = Lang::ALL
        .iter()
        .map(|l| format!(r#"<a href="{site}/{c}/index.html" lang="{c}">{}</a>"#, l.native_name(), c = l.code()))
        .collect::<Vec<_>>()
        .join(" · ");
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>404 · Air Offers</title>
{TRAVELPAYOUTS_SCRIPT}
<meta name="google-adsense-account" content="ca-pub-5441764367815214">
{ADSENSE_SCRIPT}
<style>body{{font-family:system-ui,sans-serif;color:#14213d;background:#f6f8fb;text-align:center;padding:4rem 1rem}}a{{color:#0d5eaf}}b{{color:#d52b1e}}</style>
</head>
<body>
<h1>air-offers<b>.com</b></h1>
<p>404 · Η σελίδα δεν βρέθηκε · Seite nicht gefunden · Page introuvable · Pagina non trovata · Page not found</p>
<p>{links}</p>
</body>
</html>
"#
    )
}

/// Other current fares on a post's route, so a sold-out deal still leads to a booking.
fn more_dates(lang: Lang, post: &Post, routes: &BTreeMap<String, Route>) -> String {
    let Some(route) = routes.get(&routes::slug(&post.fare.origin, &post.fare.destination)) else {
        return String::new();
    };
    let others: Vec<_> = route.fares.iter().filter(|f| f.id != post.fare.id).take(4).collect();
    if others.is_empty() {
        return String::new();
    }
    let cards: String = others.iter().map(|f| routes::fare_card(lang, f)).collect();
    format!(
        r#"<h2>{}</h2><div class="cards">{cards}</div><p><a href="../flights/{}.html">{} →</a></p>"#,
        esc(t(lang, "more_dates")),
        routes::slug(&post.fare.origin, &post.fare.destination),
        esc(t(lang, "route_offers")),
    )
}

/// The finder's data, shared by all languages: fares in one file, names in one per language.
fn write_finder_data(set: &FareSet, out: &Path) -> std::io::Result<()> {
    fs::create_dir_all(out.join("data"))?;
    let fares: Vec<_> = set
        .fares
        .iter()
        .filter(|f| f.depart > set.generated_on)
        .map(|f| {
            serde_json::json!([
                f.origin, f.destination, f.airline, f.depart, f.return_date,
                f.price_eur, f.typical_eur, f.discount_pct(), f.stops, f.booking_url,
            ])
        })
        .collect();
    fs::write(out.join("data/fares.json"), serde_json::json!({ "today": set.generated_on, "fares": fares }).to_string())?;
    fs::write(out.join("data/holidays.json"), holidays::finder_data(set.generated_on).to_string())?;
    let mut used: Vec<&str> = set.fares.iter().flat_map(|f| [f.origin.as_str(), f.destination.as_str()]).collect();
    used.sort_unstable();
    used.dedup();
    for lang in Lang::ALL {
        let names: serde_json::Map<_, _> = used
            .iter()
            .filter_map(|c| places::find(c))
            .map(|p| (p.code.to_string(), serde_json::json!({ "n": p.name(lang), "g": p.group.key() })))
            .collect();
        fs::write(out.join(format!("data/places-{}.json", lang.code())), serde_json::Value::Object(names).to_string())?;
    }
    Ok(())
}

/// Three short lines on what the site is, shown under the home page's hero.
fn trust_strip(lang: Lang) -> String {
    format!(
        r#"<ul class="trust">
  <li><b>✓</b> {}</li>
  <li><b>✓</b> {}</li>
  <li><b>✓</b> {} · <a href="about.html">{} →</a></li>
</ul>"#,
        esc(t(lang, "trust_only")),
        esc(t(lang, "trust_pay")),
        esc(t(lang, "trust_free")),
        esc(t(lang, "how_it_works")),
    )
}

/// One line above lists of fares: we find offers, the booking happens elsewhere.
pub fn trust_note(lang: Lang, about_href: &str) -> String {
    format!(
        r#"<p class="trust-note">✓ {} {} <a href="{about_href}">{}</a></p>"#,
        esc(t(lang, "trust_only")),
        esc(t(lang, "trust_pay")),
        esc(t(lang, "how_it_works")),
    )
}
