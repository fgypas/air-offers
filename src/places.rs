//! Airports and destinations, with city names in the five site languages.

use std::sync::RwLock;

use serde::{Deserialize, Serialize};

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
    Oceania,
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
            Group::Oceania => "oceania",
        }
    }

    pub fn from_key(key: &str) -> Option<Group> {
        Group::ALL.into_iter().find(|g| g.key() == key)
    }

    /// The site's region for an ISO country code.
    pub fn for_country(cc: &str) -> Group {
        const EUROPE: &str = "AL AD AM AT AZ BA BE BG BY CY CZ DE DK EE ES FI FO FR GB GE GI HR HU IE IS IT LI LT LU LV MC MD ME MK MT NL NO PL PT RO RS RU SE SI SK SM TR UA VA XK";
        const MIDDLE_EAST: &str = "AE BH IL IQ IR JO KW LB OM PS QA SA SY YE";
        const AFRICA: &str = "AO BF BI BJ BW CD CF CG CI CM CV DJ DZ EG ER ET GA GH GM GN GQ GW KE KM LR LS LY MA MG ML MR MU MW MZ NA NE NG RE RW SC SD SL SN SO SS ST SZ TD TG TN TZ UG YT ZA ZM ZW";
        const AMERICAS: &str = "AG AI AR AW BB BM BO BQ BR BS BZ CA CL CO CR CU CW DM DO EC GD GF GP GT GY HN HT JM KN KY LC MQ MX NI PA PE PR PY SR SV SX TC TT US UY VC VE VG VI";
        const OCEANIA: &str = "AU CK FJ FM GU KI MH MP NC NR NU NZ PF PG PW SB TO TV VU WF WS";
        let has = |list: &str| list.split(' ').any(|c| c == cc);
        match cc {
            "GR" => Group::Greece,
            "CH" => Group::Switzerland,
            _ if has(EUROPE) => Group::Europe,
            _ if has(MIDDLE_EAST) => Group::MiddleEast,
            _ if has(AFRICA) => Group::Africa,
            _ if has(AMERICAS) => Group::Americas,
            _ if has(OCEANIA) => Group::Oceania,
            _ => Group::Asia,
        }
    }

    pub const ALL: [Group; 8] = [
        Group::Greece,
        Group::Switzerland,
        Group::Europe,
        Group::MiddleEast,
        Group::Africa,
        Group::Asia,
        Group::Americas,
        Group::Oceania,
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
    /// ISO country code; empty for built-in places, which use `builtin_country`.
    pub country: &'static str,
}

impl Place {
    pub fn name(&self, lang: Lang) -> &'static str {
        self.names[lang.index()]
    }

    pub fn country(&self) -> &'static str {
        if self.country.is_empty() { builtin_country(self.code) } else { self.country }
    }

    pub fn is_home(&self) -> bool {
        matches!(self.group, Group::Greece | Group::Switzerland)
    }
}

use Group::*;
use OriginKind::{Home, None as No, World};

macro_rules! place {
    ($code:literal, [$($n:literal),+], $group:expr, $lat:literal, $lon:literal, $origin:expr) => {
        Place { code: $code, names: [$($n),+], group: $group, lat: $lat, lon: $lon, origin: $origin, country: "" }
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

/// A place as stored in the data files, for cities that are not in `PLACES`.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PlaceInfo {
    pub code: String,
    /// Names in the order of `Lang::ALL`: el, de, fr, it, en.
    pub names: [String; 5],
    /// A `Group::key`.
    pub group: String,
    pub lat: f64,
    pub lon: f64,
    /// ISO country code.
    #[serde(default)]
    pub country: String,
}

/// The country of a built-in place.
fn builtin_country(code: &str) -> &'static str {
    match code {
        "ATH" | "SKG" | "HER" | "RHO" | "CFU" | "JTR" | "JMK" | "CHQ" => "GR",
        "ZRH" | "GVA" | "BSL" => "CH",
        "LHR" => "GB",
        "CDG" => "FR",
        "AMS" => "NL",
        "BER" => "DE",
        "MXP" | "FCO" => "IT",
        "BCN" | "MAD" => "ES",
        "LIS" => "PT",
        "VIE" => "AT",
        "PRG" => "CZ",
        "CPH" => "DK",
        "IST" => "TR",
        "LCA" => "CY",
        "DXB" => "AE",
        "TLV" => "IL",
        "CAI" => "EG",
        "RAK" => "MA",
        "BKK" => "TH",
        "SIN" => "SG",
        "HND" => "JP",
        "JFK" => "US",
        "YUL" | "YYZ" => "CA",
        _ => "",
    }
}

/// Places added at run time, from fetched fares and saved posts.
static EXTRA: RwLock<Vec<&'static Place>> = RwLock::new(Vec::new());

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

/// Makes a place known to `get` and `all`. A place already known keeps its first entry.
pub fn register(info: &PlaceInfo) -> &'static Place {
    if let Some(p) = find(&info.code) {
        return p;
    }
    let place: &'static Place = Box::leak(Box::new(Place {
        code: leak(&info.code),
        names: [0, 1, 2, 3, 4].map(|i| leak(&info.names[i])),
        group: Group::from_key(&info.group).unwrap_or(Group::Asia),
        lat: info.lat,
        lon: info.lon,
        origin: OriginKind::None,
        country: leak(&info.country),
    }));
    EXTRA.write().expect("places lock").push(place);
    place
}

pub fn find(code: &str) -> Option<&'static Place> {
    PLACES
        .iter()
        .find(|p| p.code == code)
        .or_else(|| EXTRA.read().expect("places lock").iter().copied().find(|p| p.code == code))
}

pub fn get(code: &str) -> &'static Place {
    find(code).unwrap_or_else(|| panic!("unknown place code {code}"))
}

pub fn is_builtin(code: &str) -> bool {
    PLACES.iter().any(|p| p.code == code)
}

impl Place {
    pub fn info(&self) -> PlaceInfo {
        PlaceInfo {
            code: self.code.to_string(),
            names: self.names.map(str::to_string),
            group: self.group.key().to_string(),
            lat: self.lat,
            lon: self.lon,
            country: self.country().to_string(),
        }
    }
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
