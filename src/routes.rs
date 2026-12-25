//! Landing pages for search engines and visitors: one per route ("Zurich → Lisbon") and one
//! per departure airport ("Cheap flights from Zurich"). Every page leads to booking links.
//!
//! Routes stay online while the price history remembers them (120 days), so a page that
//! search engines have indexed does not vanish the day its fares sell out.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::fares::{Fare, FareSet};
use crate::history::History;
use crate::i18n::{fmt_date, fmt_eur, stops_text, t, Lang};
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

/// A fare as a card with its booking button. `root` leads to the site root.
pub fn fare_card(lang: Lang, fare: &Fare) -> String {
    let (o, d) = (places::get(&fare.origin), places::get(&fare.destination));
    let badge = match fare.discount_pct() {
        0 => String::new(),
        off => format!(r#" <span class="badge">−{off}%</span>"#),
    };
    let usual = if fare.typical_eur > fare.price_eur {
        format!(
            r#"<div class="muted">{}</div>"#,
            esc(&t(lang, "usually").replace("{p}", &fmt_eur(lang, fare.typical_eur)))
        )
    } else {
        String::new()
    };
    let action = match &fare.booking_url {
        Some(url) => format!(
            r#"<a class="button small" href="{}" rel="nofollow sponsored noopener" target="_blank">{}</a>"#,
            esc(url),
            esc(t(lang, "book"))
        ),
        None => format!(r#"<div class="muted small">{}</div>"#, esc(t(lang, "not_bookable"))),
    };
    format!(
        r#"<article class="card fare">
  <div class="route">{} → {}</div>
  <div class="price">{}{badge}</div>
  {usual}
  <div class="meta">{} – {} · {} · {}</div>
  {action}
</article>"#,
        esc(o.name(lang)),
        esc(d.name(lang)),
        esc(&fmt_eur(lang, fare.price_eur)),
        esc(&fmt_date(lang, fare.depart)),
        esc(&fmt_date(lang, fare.return_date)),
        esc(&stops_text(lang, fare.stops)),
        esc(&fare.airline),
    )
}

/// A list of links to routes, with their lowest price. `prefix` leads to the language folder.
fn route_links(lang: Lang, routes: &[&Route], prefix: &str, label: impl Fn(&Route) -> String) -> String {
    let mut out = String::from(r#"<ul class="links">"#);
    for r in routes {
        let price = r
            .cheapest()
            .map(|p| format!(r#" <span class="muted">{}</span>"#, esc(&t(lang, "from_price").replace("{p}", &fmt_eur(lang, p)))))
            .unwrap_or_default();
        let _ = write!(
            out,
            r#"<li><a href="{prefix}flights/{}.html">{}</a>{price}</li>"#,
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
    if let Some(usual) = route.usual.filter(|_| route.fares.len() > 0) {
        let _ = write!(body, r#"<p class="muted">{}</p>"#, esc(&t(lang, "usually").replace("{p}", &fmt_eur(lang, usual))));
    }
    if route.fares.is_empty() {
        let _ = write!(body, r#"<p class="empty">{}</p>"#, esc(t(lang, "route_none")));
    } else {
        body.push_str(r#"<div class="cards">"#);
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

pub fn hub_page(lang: Lang, set: &FareSet, routes: &BTreeMap<String, Route>, origin: &Place) -> Option<(String, String)> {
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
    // The five cheapest as cards, then every destination as a link.
    body.push_str(r#"<div class="cards">"#);
    for r in list.iter().take(6) {
        if let Some(fare) = r.fares.first() {
            body.push_str(&fare_card(lang, fare));
        }
    }
    body.push_str("</div>");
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
    let mut out = String::from(r#"<ul class="links hubs">"#);
    for hub in hubs().filter(|h| h.origin == OriginKind::Home) {
        let lowest = routes.values().filter(|r| r.origin.code == hub.code).filter_map(|r| r.cheapest()).min();
        if let Some(p) = lowest {
            let _ = write!(
                out,
                r#"<li><a href="from/{}.html">{}</a> <span class="muted">{}</span></li>"#,
                hub.code.to_lowercase(),
                esc(hub.name(lang)),
                esc(&t(lang, "from_price").replace("{p}", &fmt_eur(lang, p))),
            );
        }
    }
    out.push_str("</ul>");
    out
}
