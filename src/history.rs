//! A rolling record of what each route costs, so "usually €X" comes from real prices.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::fares::Fare;

/// How long prices are remembered.
const KEEP_DAYS: i64 = 120;

#[derive(Serialize, Deserialize, Default)]
pub struct History {
    /// "ATH-LHR" -> one entry per day: the median of that day's fares on the route.
    pub routes: BTreeMap<String, Vec<DayPrice>>,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct DayPrice {
    pub date: NaiveDate,
    pub median_eur: u32,
}

fn route(fare: &Fare) -> String {
    format!("{}-{}", fare.origin, fare.destination)
}

fn median(values: &mut [u32]) -> Option<u32> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    Some(if values.len() % 2 == 0 {
        (values[mid - 1] + values[mid]).div_ceil(2)
    } else {
        values[mid]
    })
}

impl History {
    /// Adds today's prices (replacing an earlier run of the same day) and forgets old days.
    pub fn record(&mut self, today: NaiveDate, fares: &[Fare]) {
        let mut by_route: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        for fare in fares {
            by_route.entry(route(fare)).or_default().push(fare.price_eur);
        }
        for (route, mut prices) in by_route {
            let days = self.routes.entry(route).or_default();
            days.retain(|d| d.date != today);
            if let Some(median_eur) = median(&mut prices) {
                days.push(DayPrice { date: today, median_eur });
            }
        }
        for days in self.routes.values_mut() {
            days.retain(|d| (today - d.date).num_days() < KEEP_DAYS);
            days.sort_by_key(|d| d.date);
        }
        self.routes.retain(|_, days| !days.is_empty());
    }

    /// The usual price of a route: the median of its daily medians.
    pub fn usual(&self, origin: &str, dest: &str) -> Option<u32> {
        let mut medians: Vec<u32> = self
            .routes
            .get(&format!("{origin}-{dest}"))?
            .iter()
            .map(|d| d.median_eur)
            .collect();
        median(&mut medians)
    }

    /// Sets each fare's usual price: the median of the route's daily medians.
    pub fn apply(&self, fares: &mut [Fare]) {
        for fare in fares {
            let mut medians: Vec<u32> = self
                .routes
                .get(&route(fare))
                .map(|days| days.iter().map(|d| d.median_eur).collect())
                .unwrap_or_default();
            fare.typical_eur = median(&mut medians).unwrap_or(fare.price_eur);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fare(price: u32, day: u32) -> Fare {
        let depart = NaiveDate::from_ymd_opt(2027, 3, day).unwrap();
        Fare {
            id: format!("ATH-LHR-{day}"),
            origin: "ATH".into(),
            destination: "LHR".into(),
            airline: "Aegean Airlines".into(),
            depart,
            return_date: depart + chrono::Duration::days(5),
            price_eur: price,
            typical_eur: 0,
            stops: 0,
            booking_url: None,
        }
    }

    #[test]
    fn usual_price_is_the_median_and_old_days_go() {
        let mut h = History::default();
        let d1 = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        h.record(d1, &[fare(100, 1), fare(300, 2), fare(200, 3)]);
        let d2 = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        h.record(d2, &[fare(400, 1)]);
        let mut fares = vec![fare(90, 4)];
        h.apply(&mut fares);
        assert_eq!(fares[0].typical_eur, 300); // median of 200 and 400
        assert_eq!(fares[0].discount_pct(), 70);
        // 130 days later the first day is forgotten.
        h.record(d1 + chrono::Duration::days(130), &[fare(100, 5)]);
        assert_eq!(h.routes["ATH-LHR"].len(), 2);
    }
}
