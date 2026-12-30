//! Landing pages for search engines and visitors: one per route ("Zurich → Lisbon") and one
//! per departure airport ("Cheap flights from Zurich"). Every page leads to booking links.
//!
//! Routes stay online while the price history remembers them (120 days), so a page that
//! search engines have indexed does not vanish the day its fares sell out.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::fares::{Fare, FareSet};
use crate::history::History;
use crate::i18n::{fmt_eur, fmt_range, stops_text, t, Lang};
use crate::matches::Match;
use crate::places::{self, OriginKind, Place, PLACES};
use crate::site::{esc, page};

/// How many other routes to suggest on a route page.
const RELATED: usize = 8;

pub struct Route<'a> {
    pub origin: &'static Place,
    pub dest: &'static Place,
    /// Current fares, cheapest first.
    pub fares: Vec<&'a Fare>,
    /// The usual price from the history, if known.
    pub usual: Option<u32>,
}

impl Route<'_> {
    pub fn cheapest(&self) -> Option<u32> {
        self.fares.first().map(|f| f.price_eur)
    }
}

pub fn slug(origin: &str, dest: &str) -> String {
    format!("{}-{}", origin.to_lowercase(), dest.to_lowercase())
}

/// Every route worth a page: those with fares today, and those the history remembers.
pub fn collect<'a>(set: &'a FareSet, history: &History) -> BTreeMap<String, Route<'a>> {
    let allowed = |p: &Place| !set.excluded_countries.contains(p.country());
    let mut routes: BTreeMap<String, Route<'a>> = BTreeMap::new();
    let mut add = |o: &str, d: &str| -> Option<String> {
        let (origin, dest) = (places::find(o)?, places::find(d)?);
        if !allowed(origin) || !allowed(dest) {
            return None;
        }
        let key = slug(o, d);
        routes.entry(key.clone()).or_insert_with(|| Route {
            origin,
            dest,
            fares: Vec::new(),
            usual: history.usual(o, d),
        });
        Some(key)
    };
    let mut keyed: Vec<(String, &'a Fare)> = Vec::new();
    for fare in set.fares.iter().filter(|f| f.depart > set.generated_on) {
        if let Some(key) = add(&fare.origin, &fare.destination) {
            keyed.push((key, fare));
        }
    }
    for route in history.routes.keys() {
        if let Some((o, d)) = route.split_once('-') {
            add(o, d);
        }
    }
    for (key, fare) in keyed {
        if let Some(route) = routes.get_mut(&key) {
            route.fares.push(fare);
        }
    }
    for route in routes.values_mut() {
        route.fares.sort_by_key(|f| (f.price_eur, f.depart));
    }
    routes
}

/// The "was" price and discount, shown only when the saving is worth mentioning.
pub fn saving(lang: Lang, fare: &Fare) -> String {
    let off = fare.discount_pct();
    if off < 5 {
        return String::new();
    }
    let was = fmt_eur(lang, fare.typical_eur);
    let badge = if off >= 10 { format!(r#" <span class="badge">−{off}%</span>"#) } else { String::new() };
    format!(
        r#"<s class="was" title="{}">{}</s>{badge}"#,
        esc(&t(lang, "usually").replace("{p}", &was)),
        esc(&was)
    )
}

/// A fare as a card with its booking button.
pub fn fare_card(lang: Lang, fare: &Fare) -> String {
    let (o, d) = (places::get(&fare.origin), places::get(&fare.destination));
    let action = match &fare.booking_url {
        Some(url) => format!(
            r#"<a class="button block" href="{}" rel="nofollow sponsored noopener" target="_blank">{}</a>"#,
            esc(url),
            esc(t(lang, "book"))
        ),
        None => format!(r#"<div class="muted small">{}</div>"#, esc(t(lang, "not_bookable"))),
    };
    format!(
        r#"<article class="card fare g-{group}">
  <div class="route">{o} → {d}</div>
  <div class="price-row"><span class="price">{price}</span>{saving}</div>
  <div class="when">{when}</div>
  <div class="tags"><span>{stops}</span><span>{airline}</span></div>
  {holidays}
  {action}
</article>"#,
        holidays = crate::holidays::fare_note(lang, fare),
        group = d.group.key(),
        o = esc(o.name(lang)),
        d = esc(d.name(lang)),
        price = esc(&fmt_eur(lang, fare.price_eur)),
        saving = saving(lang, fare),
        when = esc(&fmt_range(lang, fare.depart, fare.return_date)),
        stops = esc(&stops_text(lang, fare.stops)),
        airline = esc(&fare.airline),
    )
}

/// A list of links to routes, with their lowest price. `prefix` leads to the language folder.
fn route_links(lang: Lang, routes: &[&Route], prefix: &str, label: impl Fn(&Route) -> String) -> String {
    let mut out = String::from(r#"<ul class="links">"#);
    for r in routes {
        let price = r
            .cheapest()
            .map(|p| format!(r#"<span class="from">{}</span>"#, esc(&t(lang, "from_price").replace("{p}", &fmt_eur(lang, p)))))
            .unwrap_or_default();
        let _ = write!(
            out,
            r#"<li><a href="{prefix}flights/{}.html"><span>{}</span>{price}</a></li>"#,
            slug(r.origin.code, r.dest.code),
            esc(&label(r)),
        );
    }
    out.push_str("</ul>");
    out
}

fn by_price<'r, 'a>(routes: impl Iterator<Item = &'r Route<'a>>) -> Vec<&'r Route<'a>> {
    let mut list: Vec<_> = routes.collect();
    list.sort_by_key(|r| (r.cheapest().unwrap_or(u32::MAX), r.dest.code));
    list
}

pub fn route_page(lang: Lang, set: &FareSet, routes: &BTreeMap<String, Route>, route: &Route) -> (String, String) {
    let (o, d) = (route.origin.name(lang), route.dest.name(lang));
    let rel = format!("flights/{}.html", slug(route.origin.code, route.dest.code));
    let title = match route.cheapest() {
        Some(p) => t(lang, "route_title").replace("{o}", o).replace("{d}", d).replace("{p}", &fmt_eur(lang, p)),
        None => t(lang, "route_title_none").replace("{o}", o).replace("{d}", d),
    };
    let intro = t(lang, "route_intro").replace("{o}", o).replace("{d}", d);
    let mut body = format!(
        r#"<p class="crumbs"><a href="../index.html">← {all}</a> · <a href="../from/{oc}.html">{hub}</a></p>
<h1>{title}</h1>
<p class="lead">{intro}</p>
"#,
        all = esc(t(lang, "all_offers")),
        oc = route.origin.code.to_lowercase(),
        hub = esc(&t(lang, "hub_title").replace("{o}", o)),
        title = esc(&title),
        intro = esc(&intro),
    );
    if let (Some(usual), Some(low)) = (route.usual, route.cheapest()) {
        let _ = write!(
            body,
            r#"<div class="stats"><div><b>{}</b><span>{}</span></div><div><b>{}</b><span>{}</span></div><div><b>{}</b><span>{}</span></div></div>"#,
            esc(&fmt_eur(lang, low)),
            esc(&t(lang, "from_price").replace("{p}", "").trim().to_string()),
            esc(&fmt_eur(lang, usual)),
            esc(t(lang, "usually").replace("{p}", "").trim()),
            route.fares.len(),
            esc(t(lang, "results").replace("{n}", "").trim()),
        );
    }
    if route.fares.is_empty() {
        let _ = write!(body, r#"<p class="empty">{}</p>"#, esc(t(lang, "route_none")));
    } else {
        body.push_str(&crate::site::trust_note(lang, "../about.html"));
        body.push_str(r#"<div class="cards same-route">"#);
        for fare in &route.fares {
            body.push_str(&fare_card(lang, fare));
        }
        body.push_str("</div>");
    }

    // Other places from the same airport, and other airports to the same place.
    let from_here = by_price(
        routes
            .values()
            .filter(|r| r.origin.code == route.origin.code && r.dest.code != route.dest.code && r.cheapest().is_some()),
    );
    if !from_here.is_empty() {
        let _ = write!(
            body,
            "<h2>{}</h2>{}",
            esc(&t(lang, "more_from").replace("{o}", o)),
            route_links(lang, &from_here[..from_here.len().min(RELATED)], "../", |r| r.dest.name(lang).to_string())
        );
    }
    let to_there = by_price(
        routes
            .values()
            .filter(|r| r.dest.code == route.dest.code && r.origin.code != route.origin.code && r.cheapest().is_some()),
    );
    if !to_there.is_empty() {
        let _ = write!(
            body,
            "<h2>{}</h2>{}",
            esc(&t(lang, "more_to").replace("{d}", d)),
            route_links(lang, &to_there[..to_there.len().min(RELATED)], "../", |r| r.origin.name(lang).to_string())
        );
    }
    let html = page(lang, set, &rel, &title, &intro, &body);
    (rel, html)
}

/// The airports that get a page of their own: those fares are searched from.
pub fn hubs() -> impl Iterator<Item = &'static Place> {
    PLACES.iter().filter(|p| p.origin != OriginKind::None)
}

pub fn hub_page(lang: Lang, set: &FareSet, routes: &BTreeMap<String, Route>, origin: &Place, games: &[Match]) -> Option<(String, String)> {
    let list = by_price(routes.values().filter(|r| r.origin.code == origin.code && r.cheapest().is_some()));
    if list.is_empty() {
        return None;
    }
    let o = origin.name(lang);
    let rel = format!("from/{}.html", origin.code.to_lowercase());
    let title = t(lang, "hub_title").replace("{o}", o);
    let intro = t(lang, "hub_intro");
    let mut body = format!(
        r#"<p class="crumbs"><a href="../index.html">← {all}</a></p>
<h1>{title}</h1>
<p class="lead">{intro}</p>
"#,
        all = esc(t(lang, "all_offers")),
        title = esc(&title),
        intro = esc(intro),
    );
    // The cheapest as cards, then every destination as a link.
    body.push_str(&crate::site::trust_note(lang, "../about.html"));
    body.push_str(r#"<div class="cards">"#);
    for r in list.iter().take(6) {
        if let Some(fare) = r.fares.first() {
            body.push_str(&fare_card(lang, fare));
        }
    }
    body.push_str("</div>");
    if origin.origin == OriginKind::Home {
        body.push_str(&crate::matches::away_links(lang, set, games, &[origin.country()], Some(origin.code), "../"));
    }
    let _ = write!(
        body,
        "<h2>{}</h2>{}",
        esc(t(lang, "all_destinations")),
        route_links(lang, &list, "../", |r| r.dest.name(lang).to_string())
    );
    let html = page(lang, set, &rel, &title, intro, &body);
    Some((rel, html))
}

/// For the home page: each departure airport with its lowest price.
pub fn hub_links(lang: Lang, routes: &BTreeMap<String, Route>) -> String {
    let mut out = String::from(r#"<ul class="chips">"#);
    for hub in hubs().filter(|h| h.origin == OriginKind::Home) {
        let lowest = routes.values().filter(|r| r.origin.code == hub.code).filter_map(|r| r.cheapest()).min();
        if let Some(p) = lowest {
            let _ = write!(
                out,
                r#"<li><a href="from/{}.html"><span>{}</span><span class="from">{}</span></a></li>"#,
                hub.code.to_lowercase(),
                esc(hub.name(lang)),
                esc(&t(lang, "from_price").replace("{p}", &fmt_eur(lang, p))),
            );
        }
    }
    out.push_str("</ul>");
    out
}
