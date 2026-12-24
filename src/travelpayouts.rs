//! Real fares from the Travelpayouts (Aviasales) data API.
//!
//! The API returns fares cached from recent searches by Aviasales users, not live seat
//! availability, so the site shows them as "spotted" fares with a link to check.

use std::collections::HashMap;
use std::time::Duration;

use chrono::{Datelike, Months, NaiveDate};
use serde::Deserialize;

use crate::fares::Fare;
use crate::places::{Group, OriginKind, Place, PLACES};

const ENDPOINT: &str = "https://api.travelpayouts.com/aviasales/v3/prices_for_dates";
const BOOKING_HOST: &str = "https://www.aviasales.com";
/// How many months ahead to look, counting the current one.
const MONTHS_AHEAD: u32 = 6;

pub struct Travelpayouts {
    http: reqwest::Client,
    token: String,
    /// Your Travelpayouts partner id, added to booking links so bookings earn commission.
    marker: Option<String>,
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
        Travelpayouts { http, token, marker }
    }

    /// Cheapest round trips from every searched airport, for the next months.
    pub async fn fetch(&self, today: NaiveDate) -> Result<Vec<Fare>, String> {
        let start = today.with_day(1).unwrap_or(today);
        let months: Vec<String> = (0..MONTHS_AHEAD)
            .filter_map(|i| start.checked_add_months(Months::new(i)))
            .map(|m| m.format("%Y-%m").to_string())
            .collect();

        let mut fares: HashMap<String, Fare> = HashMap::new();
        let (mut calls, mut failures, mut last_error) = (0, 0, String::new());
        for origin in PLACES.iter().filter(|p| p.origin != OriginKind::None) {
            for month in &months {
                calls += 1;
                match self.query(api_code(origin), month).await {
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
        let mut fares: Vec<Fare> = fares.into_values().collect();
        fares.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(fares)
    }

    async fn query(&self, origin: &str, month: &str) -> Result<Vec<Item>, String> {
        let response = self
            .http
            .get(ENDPOINT)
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
        let dest = resolve(item.destination_airport.as_deref()).or_else(|| resolve(item.destination.as_deref()))?;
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
fn api_code(place: &Place) -> &'static str {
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
