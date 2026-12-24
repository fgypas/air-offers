//! Airports and destinations, with city names in the five site languages.

use crate::i18n::Lang;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Greece,
    Switzerland,
    Europe,
    MiddleEast,
    Africa,
    Asia,
    Americas,
}

impl Group {
    pub fn key(self) -> &'static str {
        match self {
            Group::Greece => "gr",
            Group::Switzerland => "ch",
            Group::Europe => "europe",
            Group::MiddleEast => "mideast",
            Group::Africa => "africa",
            Group::Asia => "asia",
            Group::Americas => "americas",
        }
    }

    pub const ALL: [Group; 7] = [
        Group::Greece,
        Group::Switzerland,
        Group::Europe,
        Group::MiddleEast,
        Group::Africa,
        Group::Asia,
        Group::Americas,
    ];
}

/// Where fares are searched from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OriginKind {
    /// Not searched from.
    None,
    /// A home airport in Greece or Switzerland: fares to everywhere.
    Home,
    /// A world airport: fares into Greece and Switzerland only.
    World,
}

pub struct Place {
    pub code: &'static str,
    /// Names in the order of `Lang::ALL`: el, de, fr, it, en.
    pub names: [&'static str; 5],
    pub group: Group,
    pub lat: f64,
    pub lon: f64,
    pub origin: OriginKind,
}

impl Place {
    pub fn name(&self, lang: Lang) -> &'static str {
        self.names[lang.index()]
    }

    pub fn is_home(&self) -> bool {
        matches!(self.group, Group::Greece | Group::Switzerland)
    }
}

use Group::*;
use OriginKind::{Home, None as No, World};

macro_rules! place {
    ($code:literal, [$($n:literal),+], $group:expr, $lat:literal, $lon:literal, $origin:expr) => {
        Place { code: $code, names: [$($n),+], group: $group, lat: $lat, lon: $lon, origin: $origin }
    };
}

pub const PLACES: &[Place] = &[
    // Greece
    place!("ATH", ["Αθήνα", "Athen", "Athènes", "Atene", "Athens"], Greece, 37.94, 23.94, Home),
    place!("SKG", ["Θεσσαλονίκη", "Thessaloniki", "Thessalonique", "Salonicco", "Thessaloniki"], Greece, 40.52, 22.97, Home),
    place!("HER", ["Ηράκλειο", "Heraklion", "Héraklion", "Heraklion", "Heraklion"], Greece, 35.34, 25.18, Home),
    place!("RHO", ["Ρόδος", "Rhodos", "Rhodes", "Rodi", "Rhodes"], Greece, 36.41, 28.09, No),
    place!("CFU", ["Κέρκυρα", "Korfu", "Corfou", "Corfù", "Corfu"], Greece, 39.60, 19.91, No),
    place!("JTR", ["Σαντορίνη", "Santorin", "Santorin", "Santorini", "Santorini"], Greece, 36.40, 25.48, No),
    place!("JMK", ["Μύκονος", "Mykonos", "Mykonos", "Mykonos", "Mykonos"], Greece, 37.44, 25.35, No),
    place!("CHQ", ["Χανιά", "Chania", "La Canée", "Chania", "Chania"], Greece, 35.53, 24.15, No),
    // Switzerland (Basel is EuroAirport, which serves Basel)
    place!("ZRH", ["Ζυρίχη", "Zürich", "Zurich", "Zurigo", "Zurich"], Switzerland, 47.46, 8.55, Home),
    place!("GVA", ["Γενεύη", "Genf", "Genève", "Ginevra", "Geneva"], Switzerland, 46.24, 6.11, Home),
    place!("BSL", ["Βασιλεία", "Basel", "Bâle", "Basilea", "Basel"], Switzerland, 47.59, 7.53, Home),
    // Europe
    place!("LHR", ["Λονδίνο", "London", "Londres", "Londra", "London"], Europe, 51.47, -0.45, World),
    place!("CDG", ["Παρίσι", "Paris", "Paris", "Parigi", "Paris"], Europe, 49.01, 2.55, World),
    place!("AMS", ["Άμστερνταμ", "Amsterdam", "Amsterdam", "Amsterdam", "Amsterdam"], Europe, 52.31, 4.76, World),
    place!("BER", ["Βερολίνο", "Berlin", "Berlin", "Berlino", "Berlin"], Europe, 52.37, 13.50, World),
    place!("MXP", ["Μιλάνο", "Mailand", "Milan", "Milano", "Milan"], Europe, 45.63, 8.72, World),
    place!("FCO", ["Ρώμη", "Rom", "Rome", "Roma", "Rome"], Europe, 41.80, 12.25, No),
    place!("BCN", ["Βαρκελώνη", "Barcelona", "Barcelone", "Barcellona", "Barcelona"], Europe, 41.30, 2.08, No),
    place!("MAD", ["Μαδρίτη", "Madrid", "Madrid", "Madrid", "Madrid"], Europe, 40.49, -3.57, No),
    place!("LIS", ["Λισαβόνα", "Lissabon", "Lisbonne", "Lisbona", "Lisbon"], Europe, 38.77, -9.13, No),
    place!("VIE", ["Βιέννη", "Wien", "Vienne", "Vienna", "Vienna"], Europe, 48.11, 16.57, No),
    place!("PRG", ["Πράγα", "Prag", "Prague", "Praga", "Prague"], Europe, 50.10, 14.26, No),
    place!("CPH", ["Κοπεγχάγη", "Kopenhagen", "Copenhague", "Copenaghen", "Copenhagen"], Europe, 55.62, 12.65, No),
    place!("IST", ["Κωνσταντινούπολη", "Istanbul", "Istanbul", "Istanbul", "Istanbul"], Europe, 41.26, 28.74, No),
    place!("LCA", ["Λάρνακα", "Larnaka", "Larnaca", "Larnaca", "Larnaca"], Europe, 34.88, 33.62, No),
    // Middle East
    place!("DXB", ["Ντουμπάι", "Dubai", "Dubaï", "Dubai", "Dubai"], MiddleEast, 25.25, 55.36, No),
    place!("TLV", ["Τελ Αβίβ", "Tel Aviv", "Tel-Aviv", "Tel Aviv", "Tel Aviv"], MiddleEast, 32.01, 34.89, No),
    // Africa
    place!("CAI", ["Κάιρο", "Kairo", "Le Caire", "Il Cairo", "Cairo"], Africa, 30.12, 31.41, No),
    place!("RAK", ["Μαρακές", "Marrakesch", "Marrakech", "Marrakech", "Marrakesh"], Africa, 31.61, -8.04, No),
    // Asia
    place!("BKK", ["Μπανγκόκ", "Bangkok", "Bangkok", "Bangkok", "Bangkok"], Asia, 13.69, 100.75, No),
    place!("SIN", ["Σιγκαπούρη", "Singapur", "Singapour", "Singapore", "Singapore"], Asia, 1.36, 103.99, No),
    place!("HND", ["Τόκιο", "Tokio", "Tokyo", "Tokyo", "Tokyo"], Asia, 35.55, 139.78, No),
    // Americas
    place!("JFK", ["Νέα Υόρκη", "New York", "New York", "New York", "New York"], Americas, 40.64, -73.78, World),
    place!("YUL", ["Μόντρεαλ", "Montreal", "Montréal", "Montréal", "Montreal"], Americas, 45.47, -73.74, No),
    place!("YYZ", ["Τορόντο", "Toronto", "Toronto", "Toronto", "Toronto"], Americas, 43.68, -79.63, No),
];

pub fn get(code: &str) -> &'static Place {
    PLACES
        .iter()
        .find(|p| p.code == code)
        .unwrap_or_else(|| panic!("unknown airport code {code}"))
}

/// Great-circle distance in km.
pub fn distance_km(a: &Place, b: &Place) -> f64 {
    let (la1, lo1, la2, lo2) = (
        a.lat.to_radians(),
        a.lon.to_radians(),
        b.lat.to_radians(),
        b.lon.to_radians(),
    );
    let h = ((la2 - la1) / 2.0).sin().powi(2)
        + la1.cos() * la2.cos() * ((lo2 - lo1) / 2.0).sin().powi(2);
    2.0 * 6371.0 * h.sqrt().asin()
}
