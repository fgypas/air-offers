//! Fares, where they come from, and which of them are deals.

use std::collections::HashSet;

use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::places::{self, Group, OriginKind, Place, PLACES};

/// A round-trip fare.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Fare {
    pub id: String,
    pub origin: String,
    pub destination: String,
    pub airline: String,
    pub depart: NaiveDate,
    pub return_date: NaiveDate,
    pub price_eur: u32,
    /// What this route usually costs, to judge how good the price is.
    pub typical_eur: u32,
    pub stops: u8,
    pub booking_url: Option<String>,
}

impl Fare {
    pub fn discount_pct(&self) -> u32 {
        if self.typical_eur == 0 || self.price_eur >= self.typical_eur {
            return 0;
        }
        (100 * (self.typical_eur - self.price_eur) + self.typical_eur / 2) / self.typical_eur
    }

    pub fn nights(&self) -> i64 {
        (self.return_date - self.depart).num_days()
    }
}

/// What `fetch` writes to data/fares.json.
#[derive(Serialize, Deserialize)]
pub struct FareSet {
    pub generated_on: NaiveDate,
    pub source: String,
    /// True when the prices are made up, so the site says so.
    pub sample: bool,
    pub fares: Vec<Fare>,
    /// Places the fares use that are not built in.
    #[serde(default)]
    pub places: Vec<crate::places::PlaceInfo>,
    /// Fares around upcoming matches, kept apart so they do not sway the finder or usual prices.
    #[serde(default)]
    pub match_fares: Vec<Fare>,
    /// The Travelpayouts partner id, for search links.
    #[serde(default)]
    pub marker: Option<String>,
    /// Countries left out because of a "Do Not Travel" advisory (ISO codes).
    #[serde(default)]
    pub excluded_countries: std::collections::BTreeSet<String>,
}

/// A source of fares. A real one (Travelpayouts, Duffel, …) implements this next to
/// `SampleProvider`.
pub trait FareProvider {
    fn name(&self) -> &'static str;
    fn is_sample(&self) -> bool;
    fn fetch(&self, today: NaiveDate) -> Result<Vec<Fare>, String>;
}

/// Made-up but plausible fares, the same for the same day.
pub struct SampleProvider;

impl FareProvider for SampleProvider {
    fn name(&self) -> &'static str {
        "sample"
    }

    fn is_sample(&self) -> bool {
        true
    }

    fn fetch(&self, today: NaiveDate) -> Result<Vec<Fare>, String> {
        let mut rng = Rng::new(today.num_days_from_ce() as u64);
        let mut fares = Vec::new();
        for origin in PLACES.iter().filter(|p| p.origin != OriginKind::None) {
            for dest in PLACES.iter().filter(|d| d.code != origin.code) {
                // World airports only get fares into Greece and Switzerland.
                if origin.origin == OriginKind::World && !dest.is_home() {
                    continue;
                }
                // Skip hops inside Switzerland: nobody flies Zurich to Basel.
                if origin.group == Group::Switzerland && dest.group == Group::Switzerland {
                    continue;
                }
                for _ in 0..2 {
                    fares.push(sample_fare(&mut rng, today, origin, dest));
                }
            }
        }
        dedupe(&mut fares);
        Ok(fares)
    }
}

fn sample_fare(rng: &mut Rng, today: NaiveDate, origin: &Place, dest: &Place) -> Fare {
    let km = places::distance_km(origin, dest);
    let long_haul = km > 4500.0;
    let domestic_gr = origin.group == Group::Greece && dest.group == Group::Greece;

    let depart = today + Duration::days(7 + rng.below(150) as i64);
    let nights = if long_haul { 7 + rng.below(12) } else { 3 + rng.below(12) };
    let return_date = depart + Duration::days(nights as i64);

    let mut typical = if domestic_gr {
        50.0 + 0.10 * km
    } else if km < 1000.0 {
        60.0 + 0.12 * km
    } else if !long_haul {
        90.0 + 0.09 * km
    } else {
        250.0 + 0.055 * km
    };
    // Greek islands and beaches cost more in high summer.
    if dest.group == Group::Greece && matches!(depart.month(), 7 | 8) {
        typical *= 1.25;
    }
    let price = typical * (0.45 + rng.unit() * 0.70);

    let hub = matches!(origin.code, "ZRH" | "GVA" | "ATH" | "LHR" | "CDG" | "AMS" | "JFK");
    let stops = if long_haul {
        if hub && rng.unit() < 0.4 { 0 } else { 1 }
    } else if km > 1800.0 {
        u8::from(rng.unit() < 0.3)
    } else {
        u8::from(rng.unit() < 0.1)
    };

    let airlines = airlines_for(origin, dest, long_haul, domestic_gr);
    let airline = airlines[rng.below(airlines.len() as u64) as usize];

    Fare {
        id: format!("{}-{}-{}", origin.code, dest.code, depart.format("%Y%m%d")),
        origin: origin.code.into(),
        destination: dest.code.into(),
        airline: airline.into(),
        depart,
        return_date,
        price_eur: price.round() as u32,
        typical_eur: typical.round() as u32,
        stops,
        booking_url: None,
    }
}

fn airlines_for(origin: &Place, dest: &Place, long_haul: bool, domestic_gr: bool) -> &'static [&'static str] {
    if domestic_gr {
        return &["Aegean Airlines", "Sky Express", "Olympic Air"];
    }
    if long_haul {
        return &["Emirates", "Qatar Airways", "Turkish Airlines", "SWISS", "Lufthansa", "Etihad Airways"];
    }
    match origin.code {
        "LHR" => &["British Airways", "easyJet", "Aegean Airlines", "SWISS"],
        "CDG" => &["Air France", "Transavia", "Aegean Airlines", "SWISS", "easyJet"],
        "AMS" => &["KLM", "Transavia", "easyJet"],
        "BER" => &["easyJet", "Ryanair", "Aegean Airlines", "SWISS"],
        "MXP" => &["easyJet", "ITA Airways", "Volotea", "SWISS"],
        _ if origin.group == Group::Switzerland || dest.group == Group::Switzerland => {
            &["SWISS", "Edelweiss", "easyJet", "Helvetic Airways", "Aegean Airlines"]
        }
        _ => &["Aegean Airlines", "Ryanair", "easyJet", "Wizz Air", "Volotea", "Transavia"],
    }
}

fn dedupe(fares: &mut Vec<Fare>) {
    let mut seen = HashSet::new();
    fares.retain(|f| seen.insert(f.id.clone()));
}

/// The best fares to write posts about: big savings, at most one per origin and one per
/// destination, skipping fares that already have a post.
pub fn pick_deals<'a>(fares: &'a [Fare], already_posted: &HashSet<String>, max: usize) -> Vec<&'a Fare> {
    let mut candidates: Vec<&Fare> = fares
        .iter()
        .filter(|f| f.discount_pct() >= 35 && !already_posted.contains(&f.id))
        .collect();
    candidates.sort_by(|a, b| {
        b.discount_pct()
            .cmp(&a.discount_pct())
            .then(a.price_eur.cmp(&b.price_eur))
    });
    let (mut origins, mut dests) = (HashSet::new(), HashSet::new());
    let mut picked = Vec::new();
    for fare in candidates {
        if picked.len() == max {
            break;
        }
        if origins.contains(&fare.origin) || dests.contains(&fare.destination) {
            continue;
        }
        origins.insert(fare.origin.clone());
        dests.insert(fare.destination.clone());
        picked.push(fare);
    }
    picked
}

/// SplitMix64: small, deterministic, good enough for sample data.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_is_deterministic_and_valid() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        let a = SampleProvider.fetch(day).unwrap();
        let b = SampleProvider.fetch(day).unwrap();
        assert_eq!(a.len(), b.len());
        assert!(a.len() > 100);
        for f in &a {
            assert!(f.return_date > f.depart && f.depart > day);
            assert!(f.price_eur > 0 && f.typical_eur > 0);
            let o = places::get(&f.origin);
            if o.origin == OriginKind::World {
                assert!(places::get(&f.destination).is_home());
            }
        }
    }

    #[test]
    fn deals_are_diverse_and_new() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        let fares = SampleProvider.fetch(day).unwrap();
        let first = pick_deals(&fares, &HashSet::new(), 8);
        assert_eq!(first.len(), 8);
        let origins: HashSet<_> = first.iter().map(|f| &f.origin).collect();
        assert_eq!(origins.len(), 8);
        let posted: HashSet<String> = first.iter().map(|f| f.id.clone()).collect();
        let second = pick_deals(&fares, &posted, 8);
        assert!(second.iter().all(|f| !posted.contains(&f.id)));
    }
}
