//! Countries under an official travel warning, which the site leaves out.
//!
//! Source: the German Federal Foreign Office (Auswärtiges Amt) open-data feed of travel and
//! safety advice. A country is left out when it has a formal travel warning (Reisewarnung)
//! for the whole country. Countries can also be added by hand in data/exclusions.json, for
//! example from the Swiss FDFA's travel advice, which has no machine-readable feed.

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

pub const SOURCE_URL: &str = "https://www.auswaertiges-amt.de/opendata/travelwarning";
pub const SOURCE_NAME: &str = "Auswärtiges Amt (German Federal Foreign Office): Reisewarnung";

/// What is saved in data/advisories.json, and used when the feed cannot be read.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Advisories {
    pub fetched_on: Option<NaiveDate>,
    pub source: String,
    /// ISO 3166-1 alpha-2 codes.
    pub do_not_travel: BTreeSet<String>,
}

/// data/exclusions.json: countries left out by hand.
#[derive(Serialize, Deserialize, Default)]
pub struct Manual {
    #[serde(default)]
    pub note: String,
    /// ISO 3166-1 alpha-2 codes, such as "IQ".
    #[serde(default)]
    pub countries: BTreeSet<String>,
}

#[derive(Deserialize)]
struct Feed {
    response: HashMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "countryCode")]
    country_code: Option<String>,
    #[serde(default)]
    warning: bool,
}

impl Advisories {
    pub fn excludes(&self, country: &str) -> bool {
        !country.is_empty() && self.do_not_travel.contains(country)
    }

    pub fn add_manual(&mut self, manual: &Manual) {
        self.do_not_travel
            .extend(manual.countries.iter().map(|c| c.trim().to_ascii_uppercase()).filter(|c| c.len() == 2));
    }
}

pub async fn fetch(today: NaiveDate) -> Result<Advisories, String> {
    let body = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent("air-offers-site")
        .build()
        .map_err(|e| e.to_string())?
        .get(SOURCE_URL)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("travel warnings: {}", e.without_url()))?
        .text()
        .await
        .map_err(|e| e.without_url().to_string())?;
    parse(&body, today)
}

pub fn parse(body: &str, today: NaiveDate) -> Result<Advisories, String> {
    let feed: Feed = serde_json::from_str(body).map_err(|e| format!("travel warnings: {e}"))?;
    // The feed has one entry per country, plus a few fields such as lastModified.
    let entries: Vec<Entry> = feed
        .response
        .into_values()
        .filter(|v| v.is_object())
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect();
    // A real feed covers about 200 countries; anything much smaller is broken.
    if entries.len() < 100 {
        return Err(format!("travel warnings: only {} countries", entries.len()));
    }
    let do_not_travel = entries
        .into_iter()
        .filter(|e| e.warning)
        .filter_map(|e| e.country_code)
        .map(|c| c.to_ascii_uppercase())
        .filter(|c| c.len() == 2)
        .collect();
    Ok(Advisories { fetched_on: Some(today), source: SOURCE_NAME.into(), do_not_travel })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_full_travel_warnings() {
        let mut entries = vec![
            r#""1":{"countryCode":"IQ","warning":true,"partialWarning":false}"#.to_string(),
            r#""2":{"countryCode":"EG","warning":false,"partialWarning":true}"#.to_string(),
            r#""3":{"countryCode":"GR","warning":false,"partialWarning":false}"#.to_string(),
        ];
        for i in 10..130 {
            entries.push(format!(r#""{i}":{{"countryCode":"X{i}","warning":false}}"#));
        }
        let body = format!(r#"{{"response":{{"lastModified":1,{}}}}}"#, entries.join(","));
        let mut a = parse(&body, NaiveDate::from_ymd_opt(2026, 12, 25).unwrap()).unwrap();
        assert_eq!(a.do_not_travel, BTreeSet::from(["IQ".to_string()]));
        // A partial warning (only some regions) does not exclude the country.
        assert!(!a.excludes("EG") && !a.excludes("GR"));
        a.add_manual(&Manual { note: String::new(), countries: BTreeSet::from([" ve ".to_string()]) });
        assert!(a.excludes("VE"));
    }

    #[test]
    fn rejects_a_broken_feed() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        assert!(parse(r#"{"response":{}}"#, day).is_err());
        assert!(parse("[]", day).is_err());
    }
}
