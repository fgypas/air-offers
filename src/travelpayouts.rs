//! Real fares from the Travelpayouts (Aviasales) data API.
//!
//! The API returns fares cached from recent searches by Aviasales users, not live seat
//! availability, so the site shows them as "spotted" fares with a link to check.

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use chrono::{Datelike, Months, NaiveDate};
use serde::Deserialize;

use crate::fares::Fare;
use crate::i18n::Lang;
use crate::matches::Match;
use crate::places::{self, Group, OriginKind, Place, PlaceInfo, PLACES};

const ENDPOINT: &str = "https://api.travelpayouts.com/aviasales/v3/prices_for_dates";
const BOOKING_HOST: &str = "https://www.aviasales.com";
/// How many months ahead to look, counting the current one.
const MONTHS_AHEAD: u32 = 6;
/// How many fares to keep per route: the cheapest ones.
const PER_ROUTE: usize = 5;

/// A city's names and position, from the Travelpayouts city lists.
#[derive(Clone, Debug)]
pub struct City {
    pub names: [String; 5],
    pub country: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Deserialize)]
struct CityEntry {
    code: String,
    name: Option<String>,
    #[serde(default)]
    name_translations: HashMap<String, String>,
    country_code: Option<String>,
    coordinates: Option<Coordinates>,
}

#[derive(Deserialize)]
struct Coordinates {
    lat: f64,
    lon: f64,
}

pub struct Travelpayouts {
    http: reqwest::Client,
    token: String,
    /// Your Travelpayouts partner id, added to booking links so bookings earn commission.
    marker: Option<String>,
    /// City code -> names in the site languages.
    cities: HashMap<String, City>,
}

#[derive(Deserialize)]
struct Response {
    success: Option<bool>,
    #[serde(default)]
    data: Vec<Item>,
    error: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Item {
    pub origin: Option<String>,
    pub destination: Option<String>,
    pub origin_airport: Option<String>,
    pub destination_airport: Option<String>,
    pub price: Option<f64>,
    pub airline: Option<String>,
    pub departure_at: Option<String>,
    pub return_at: Option<String>,
    pub transfers: Option<u8>,
    pub return_transfers: Option<u8>,
    pub link: Option<String>,
}

impl Travelpayouts {
    pub fn new(token: String, marker: Option<String>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("air-offers-site")
            .build()
            .expect("HTTP client");
        Travelpayouts { http, token, marker, cities: HashMap::new() }
    }

    /// Loads the city names in each site language, so every destination can be named.
    pub async fn load_cities(&mut self) -> Result<(), String> {
        let mut cities: HashMap<String, City> = HashMap::new();
        for lang in Lang::ALL {
            eprintln!("fetch: city names ({})", lang.code());
            let url = format!("https://api.travelpayouts.com/data/{}/cities.json", lang.code());
            let body = self
                .http
                .get(&url)
                .timeout(Duration::from_secs(120))
                .send()
                .await
                .and_then(|r| r.error_for_status())
                .map_err(|e| format!("city names ({}): {}", lang.code(), e.without_url()))?
                .text()
                .await
                .map_err(|e| e.without_url().to_string())?;
            let entries: Vec<CityEntry> =
                serde_json::from_str(&body).map_err(|e| format!("city names ({}): {e}", lang.code()))?;
            for e in entries {
                let english = e.name_translations.get("en").cloned();
                let Some(name) = e.name.or(english.clone()).filter(|n| !n.trim().is_empty()) else {
                    continue;
                };
                let city = cities.entry(e.code.clone()).or_insert_with(|| City {
                    names: Default::default(),
                    country: e.country_code.clone().unwrap_or_default(),
                    lat: e.coordinates.as_ref().map_or(0.0, |c| c.lat),
                    lon: e.coordinates.as_ref().map_or(0.0, |c| c.lon),
                });
                city.names[lang.index()] = name;
                // Keep an English name for languages whose list lacks the city.
                if let Some(en) = english {
                    if city.names[Lang::En.index()].is_empty() {
                        city.names[Lang::En.index()] = en;
                    }
                }
            }
        }
        // Fill gaps with the English name.
        for city in cities.values_mut() {
            let fallback = city.names[Lang::En.index()].clone();
            for name in city.names.iter_mut().filter(|n| n.is_empty()) {
                name.clone_from(&fallback);
            }
        }
        cities.retain(|_, c| c.names.iter().all(|n| !n.is_empty()));
        if cities.is_empty() {
            return Err("the city name lists are empty".into());
        }
        self.cities = cities;
        Ok(())
    }

    /// Cheapest round trips from every searched airport, for the next months, and the
    /// places they go to that are not built in.
    pub async fn fetch(&self, today: NaiveDate) -> Result<(Vec<Fare>, Vec<PlaceInfo>), String> {
        let start = today.with_day(1).unwrap_or(today);
        let months: Vec<String> = (0..MONTHS_AHEAD)
            .filter_map(|i| start.checked_add_months(Months::new(i)))
            .map(|m| m.format("%Y-%m").to_string())
            .collect();

        let mut fares: HashMap<String, Fare> = HashMap::new();
        let (mut calls, mut failures, mut last_error) = (0, 0, String::new());
        for origin in PLACES.iter().filter(|p| p.origin != OriginKind::None) {
            eprintln!("fetch: searching from {} ({} so far)", origin.code, fares.len());
            for month in &months {
                calls += 1;
                match self.query(api_code(origin), None, month).await {
                    Ok(items) => {
                        for item in items {
                            if let Some(fare) = self.to_fare(&item, origin, today) {
                                // Keep the cheapest fare for each route and day.
                                let keep = fares.get(&fare.id).is_none_or(|f| fare.price_eur < f.price_eur);
                                if keep {
                                    fares.insert(fare.id.clone(), fare);
                                }
                            }
                        }
                    }
                    Err(e) => {
                        failures += 1;
                        eprintln!("fetch: {} {month}: {e}", origin.code);
                        last_error = e;
                    }
                }
                // Be gentle with the API.
                tokio::time::sleep(Duration::from_millis(150)).await;
            }
        }
        if failures == calls {
            return Err(format!("every Travelpayouts request failed; last error: {last_error}"));
        }
        // Keep the cheapest few per route, so the finder stays small.
        let mut by_route: HashMap<(String, String), Vec<Fare>> = HashMap::new();
        for fare in fares.into_values() {
            by_route.entry((fare.origin.clone(), fare.destination.clone())).or_default().push(fare);
        }
        let mut fares: Vec<Fare> = by_route
            .into_values()
            .flat_map(|mut route| {
                route.sort_by_key(|f| f.price_eur);
                route.truncate(PER_ROUTE);
                route
            })
            .collect();
        fares.sort_by(|a, b| a.id.cmp(&b.id));

        let mut codes: Vec<&str> = fares
            .iter()
            .flat_map(|f| [f.origin.as_str(), f.destination.as_str()])
            .filter(|c| !places::is_builtin(c))
            .collect();
        codes.sort_unstable();
        codes.dedup();
        let extra = codes.into_iter().map(|c| places::get(c).info()).collect();
        Ok((fares, extra))
    }

    /// Fares that fit upcoming matches, and the places they go to. A route that cannot be
    /// searched is skipped: its matches get a search link instead.
    pub async fn fetch_matches(&self, today: NaiveDate, matches: &[Match]) -> (Vec<Fare>, Vec<PlaceInfo>) {
        let upcoming: Vec<&Match> = matches.iter().filter(|m| m.upcoming(today)).collect();
        let mut extra: HashMap<String, PlaceInfo> = HashMap::new();
        let mut searches = BTreeSet::new();
        for m in &upcoming {
            let Some(dest) = m.destination() else { continue };
            let Some(place) = places::find(dest).or_else(|| self.city_place(dest)) else {
                println!("::warning::matches: no city with the code {dest}");
                continue;
            };
            extra.insert(dest.to_string(), place.info());
            for origin in m.origins() {
                for before in [1, 3] {
                    let month = (m.date - chrono::Duration::days(before)).format("%Y-%m").to_string();
                    searches.insert((origin, place.code, month));
                }
            }
        }
        eprintln!("fetch: {} matches, {} searches", upcoming.len(), searches.len());
        let mut fares: HashMap<(String, NaiveDate), Fare> = HashMap::new();
        // Three at a time: quicker, and still gentle with the API.
        let searches: Vec<_> = searches.into_iter().collect();
        let run = async |s: Option<&(&'static str, &'static str, String)>| {
            let (origin, dest, month) = s?;
            let answer = self.query(api_code(places::get(origin)), Some(api_code(places::get(dest))), month).await;
            Some((places::get(origin), *dest, month.clone(), answer))
        };
        let (mut answers, mut failed_groups) = (Vec::new(), 0);
        for group in searches.chunks(3) {
            let (a, b, c) = tokio::join!(run(group.first()), run(group.get(1)), run(group.get(2)));
            let group: Vec<_> = [a, b, c].into_iter().flatten().collect();
            failed_groups += u32::from(group.iter().all(|x| x.3.is_err()));
            answers.extend(group);
            if failed_groups >= 3 {
                eprintln!("fetch: the match searches keep failing; leaving out the rest");
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        for (origin, dest, month, answer) in answers {
            match answer {
                Ok(items) => {
                    for fare in items.iter().filter_map(|i| self.to_fare(i, origin, today)) {
                        if !upcoming.iter().any(|m| m.fits(&fare)) {
                            continue;
                        }
                        let key = (fare.id.clone(), fare.return_date);
                        if fares.get(&key).is_none_or(|f| fare.price_eur < f.price_eur) {
                            fares.insert(key, fare);
                        }
                    }
                }
                Err(e) => eprintln!("fetch: {}-{dest} {month}: {e}", origin.code),
            }
        }
        let mut fares: Vec<Fare> = fares.into_values().collect();
        fares.sort_by(|a, b| (&a.id, a.return_date).cmp(&(&b.id, b.return_date)));
        (fares, extra.into_values().filter(|p| !places::is_builtin(&p.code)).collect())
    }

    async fn query(&self, origin: &str, destination: Option<&str>, month: &str) -> Result<Vec<Item>, String> {
        let mut request = self.http.get(ENDPOINT);
        if let Some(d) = destination {
            request = request.query(&[("destination", d)]);
        }
        let response = request
            .query(&[
                ("origin", origin),
                ("departure_at", month),
                ("one_way", "false"),
                ("currency", "eur"),
                ("sorting", "price"),
                ("unique", "false"),
                ("limit", "1000"),
            ])
            .header("X-Access-Token", &self.token)
            .send()
            .await
            .map_err(|e| format!("request failed: {}", e.without_url()))?;
        let status = response.status();
        let body = response.text().await.map_err(|e| e.without_url().to_string())?;
        if !status.is_success() {
            return Err(format!("HTTP {status}: {}", body.chars().take(200).collect::<String>()));
        }
        let parsed: Response = serde_json::from_str(&body).map_err(|e| format!("unexpected response: {e}"))?;
        if parsed.success == Some(false) {
            return Err(parsed.error.unwrap_or_else(|| "request rejected".into()));
        }
        Ok(parsed.data)
    }

    pub fn to_fare(&self, item: &Item, searched: &Place, today: NaiveDate) -> Option<Fare> {
        let origin = resolve(item.origin_airport.as_deref())
            .or_else(|| resolve(item.origin.as_deref()))
            .unwrap_or(searched);
        let dest = resolve(item.destination_airport.as_deref())
            .or_else(|| resolve(item.destination.as_deref()))
            .or_else(|| self.city_place(item.destination.as_deref()?))?;
        if origin.code == dest.code {
            return None;
        }
        // World airports only matter for fares into Greece and Switzerland.
        if origin.origin == OriginKind::World && !dest.is_home() {
            return None;
        }
        if origin.group == Group::Switzerland && dest.group == Group::Switzerland {
            return None;
        }
        let depart = date(item.departure_at.as_deref()?)?;
        let return_date = date(item.return_at.as_deref()?)?;
        if depart <= today || return_date <= depart {
            return None;
        }
        let price = item.price.filter(|p| *p > 0.0)?.round() as u32;
        let airline = item.airline.as_deref().map(airline_name).unwrap_or_default();
        let stops = item.transfers.unwrap_or(0).max(item.return_transfers.unwrap_or(0));
        let booking_url = item.link.as_deref().map(|link| self.booking_url(link));
        Some(Fare {
            id: format!("{}-{}-{}", origin.code, dest.code, depart.format("%Y%m%d")),
            origin: origin.code.into(),
            destination: dest.code.into(),
            airline,
            depart,
            return_date,
            price_eur: price,
            // Filled in from the price history.
            typical_eur: price,
            stops,
            booking_url,
        })
    }

    /// A destination that is not built in, named from the city lists.
    fn city_place(&self, code: &str) -> Option<&'static Place> {
        let city = self.cities.get(code)?;
        Some(places::register(&PlaceInfo {
            code: code.to_string(),
            names: city.names.clone(),
            group: Group::for_country(&city.country).key().to_string(),
            lat: city.lat,
            lon: city.lon,
            country: city.country.clone(),
        }))
    }

    #[cfg(test)]
    pub fn with_cities(mut self, cities: HashMap<String, City>) -> Self {
        self.cities = cities;
        self
    }

    fn booking_url(&self, link: &str) -> String {
        let mut url = if link.starts_with("http") {
            link.to_string()
        } else {
            format!("{BOOKING_HOST}{link}")
        };
        if let Some(marker) = &self.marker {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str("marker=");
            url.push_str(marker);
        }
        url
    }
}

/// "2027-03-01T10:20:00+02:00" -> 2027-03-01
fn date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()
}

/// City codes the API may use for our airports.
const CITY_CODES: &[(&str, &str)] = &[
    ("LON", "LHR"),
    ("PAR", "CDG"),
    ("ROM", "FCO"),
    ("MIL", "MXP"),
    ("NYC", "JFK"),
    ("TYO", "HND"),
    ("YMQ", "YUL"),
    ("YTO", "YYZ"),
    ("EAP", "BSL"),
    ("MLH", "BSL"),
    ("BKK", "BKK"),
    ("DXB", "DXB"),
    ("IST", "IST"),
    ("BER", "BER"),
    ("AMS", "AMS"),
    // Other airports of the same cities.
    ("LGW", "LHR"),
    ("STN", "LHR"),
    ("LTN", "LHR"),
    ("ORY", "CDG"),
    ("BVA", "CDG"),
    ("CIA", "FCO"),
    ("LIN", "MXP"),
    ("BGY", "MXP"),
    ("EWR", "JFK"),
    ("LGA", "JFK"),
    ("NRT", "HND"),
    ("DMK", "BKK"),
    ("SAW", "IST"),
    ("DWC", "DXB"),
];

/// The place for an airport or city code, if the site covers it.
fn resolve(code: Option<&str>) -> Option<&'static Place> {
    let code = code?;
    let airport = CITY_CODES.iter().find(|(c, _)| *c == code).map_or(code, |(_, a)| *a);
    PLACES.iter().find(|p| p.code == airport)
}

/// The code to search from: the city code where the API groups several airports.
pub fn api_code(place: &Place) -> &'static str {
    match place.code {
        "LHR" => "LON",
        "CDG" => "PAR",
        "MXP" => "MIL",
        "JFK" => "NYC",
        code => code,
    }
}

const AIRLINES: &[(&str, &str)] = &[
    ("A3", "Aegean Airlines"), ("OA", "Olympic Air"), ("GQ", "Sky Express"),
    ("LX", "SWISS"), ("WK", "Edelweiss"), ("2L", "Helvetic Airways"),
    ("U2", "easyJet"), ("EC", "easyJet"), ("DS", "easyJet"),
    ("FR", "Ryanair"), ("RK", "Ryanair"), ("AL", "Ryanair"),
    ("W6", "Wizz Air"), ("W4", "Wizz Air"), ("W9", "Wizz Air"), ("5W", "Wizz Air"),
    ("V7", "Volotea"), ("HV", "Transavia"), ("TO", "Transavia"),
    ("BA", "British Airways"), ("AF", "Air France"), ("KL", "KLM"),
    ("LH", "Lufthansa"), ("EW", "Eurowings"), ("OS", "Austrian Airlines"), ("SN", "Brussels Airlines"),
    ("DE", "Condor"), ("4Y", "Discover Airlines"),
    ("TK", "Turkish Airlines"), ("PC", "Pegasus Airlines"), ("XQ", "SunExpress"),
    ("EK", "Emirates"), ("QR", "Qatar Airways"), ("EY", "Etihad Airways"), ("FZ", "flydubai"),
    ("AZ", "ITA Airways"), ("IB", "Iberia"), ("VY", "Vueling"), ("UX", "Air Europa"),
    ("TP", "TAP Air Portugal"), ("SK", "SAS"), ("LO", "LOT"), ("AY", "Finnair"),
    ("DY", "Norwegian"), ("D8", "Norwegian"), ("BT", "airBaltic"), ("FI", "Icelandair"),
    ("JU", "Air Serbia"), ("OU", "Croatia Airlines"), ("RO", "TAROM"), ("FB", "Bulgaria Air"),
    ("CY", "Cyprus Airways"), ("LY", "El Al"), ("MS", "EgyptAir"), ("AT", "Royal Air Maroc"),
    ("DL", "Delta"), ("UA", "United"), ("AA", "American Airlines"), ("AC", "Air Canada"),
    ("TS", "Air Transat"), ("B6", "JetBlue"), ("VS", "Virgin Atlantic"),
    ("TG", "Thai Airways"), ("SQ", "Singapore Airlines"), ("NH", "ANA"), ("JL", "Japan Airlines"),
    ("CX", "Cathay Pacific"), ("MU", "China Eastern"), ("CA", "Air China"), ("AI", "Air India"),
    ("SV", "Saudia"), ("WY", "Oman Air"), ("GF", "Gulf Air"), ("RJ", "Royal Jordanian"),
];

fn airline_name(code: &str) -> String {
    AIRLINES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or_else(|| code.to_string(), |(_, n)| n.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(json: &str) -> Item {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn maps_an_item_to_a_fare() {
        let tp = Travelpayouts::new("t".into(), Some("12345".into()));
        let today = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let ath = crate::places::get("ATH");
        let fare = tp
            .to_fare(
                &item(r#"{"origin":"ATH","destination":"LON","origin_airport":"ATH","destination_airport":"STN",
                  "price":89,"airline":"FR","departure_at":"2027-02-03T06:10:00+02:00",
                  "return_at":"2027-02-10T19:00:00+00:00","transfers":0,"return_transfers":1,
                  "link":"/search/ATH0302LON10021?t=abc"}"#),
                ath,
                today,
            )
            .unwrap();
        assert_eq!(fare.id, "ATH-LHR-20270203");
        assert_eq!(fare.airline, "Ryanair");
        assert_eq!(fare.stops, 1);
        assert_eq!(
            fare.booking_url.as_deref(),
            Some("https://www.aviasales.com/search/ATH0302LON10021?t=abc&marker=12345")
        );
    }

    #[test]
    fn names_cities_from_the_lists() {
        let tirana = City {
            names: ["Τίρανα", "Tirana", "Tirana", "Tirana", "Tirana"].map(String::from),
            country: "AL".into(),
            lat: 41.3,
            lon: 19.8,
        };
        let tp = Travelpayouts::new("t".into(), None).with_cities(HashMap::from([("TIA".to_string(), tirana)]));
        let today = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let fare = tp
            .to_fare(
                &item(r#"{"origin":"ATH","destination":"TIA","destination_airport":"TIA","price":49,
                  "departure_at":"2027-02-12T15:50:00+02:00","return_at":"2027-02-14T06:50:00+01:00"}"#),
                crate::places::get("ATH"),
                today,
            )
            .unwrap();
        let place = crate::places::get(&fare.destination);
        assert_eq!(place.name(Lang::El), "Τίρανα");
        assert_eq!(place.group, Group::Europe);
    }

    #[test]
    fn drops_what_the_site_does_not_cover() {
        let tp = Travelpayouts::new("t".into(), None);
        let today = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let lhr = crate::places::get("LHR");
        // From London to Rome: not into Greece or Switzerland.
        let rome = item(r#"{"origin":"LON","destination":"ROM","price":50,
            "departure_at":"2027-02-03","return_at":"2027-02-05"}"#);
        assert!(tp.to_fare(&rome, lhr, today).is_none());
        // An unknown destination, and a one-way fare.
        let zzz = item(r#"{"origin":"LON","destination":"ZZZ","price":50,
            "departure_at":"2027-02-03","return_at":"2027-02-05"}"#);
        assert!(tp.to_fare(&zzz, lhr, today).is_none());
        let one_way = item(r#"{"origin":"LON","destination":"ATH","price":50,"departure_at":"2027-02-03"}"#);
        assert!(tp.to_fare(&one_way, lhr, today).is_none());
    }
}
