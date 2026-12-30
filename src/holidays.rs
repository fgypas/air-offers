//! Public and school holidays for Greece and the 26 Swiss cantons: notes on fares, data for
//! the finder, and the holiday pages ("Long weekends 2027 in Switzerland").
//!
//! Sources
//! - Swiss public holidays: SECO, "Feiertage Schweiz" (as of 12.12.2024), completed with the
//!   other cantonal holidays listed by openholidaysapi.org. Dates are calculated.
//! - Swiss school holidays: EDK / CDIP - IDES, "Schulferien 2027" (as of 13.05.2026). They
//!   follow no rule: add the next EDK sheet to `EDK` when it is published.
//! - Greek public holidays: calculated from the (Orthodox) Easter date.
//! - Greek school holidays: Presidential Decree 79/2017, article 3 (primary schools).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use chrono::{Datelike, Duration, NaiveDate, Weekday};

use crate::fares::{Fare, FareSet};
use crate::i18n::{fmt_range, t, Lang};
use crate::places::{self, Group, OriginKind};
use crate::routes::fare_card;
use crate::site::{esc, page};

/// Region code for Greece; Swiss regions use the canton codes ("GR" is Graubünden).
pub const GREECE: &str = "HELLAS";

/// Canton codes with their names (el, de, fr, it, en).
pub const CANTONS: [(&str, [&str; 5]); 26] = [
    ("AG", ["Άαργκαου", "Aargau", "Argovie", "Argovia", "Aargau"]),
    ("AI", ["Άππεντσελ Ίνερροντεν", "Appenzell Innerrhoden", "Appenzell Rhodes-Intérieures", "Appenzello Interno", "Appenzell Innerrhoden"]),
    ("AR", ["Άππεντσελ Άουσερροντεν", "Appenzell Ausserrhoden", "Appenzell Rhodes-Extérieures", "Appenzello Esterno", "Appenzell Ausserrhoden"]),
    ("BE", ["Βέρνη", "Bern", "Berne", "Berna", "Bern"]),
    ("BL", ["Βασιλεία-Ύπαιθρος", "Basel-Landschaft", "Bâle-Campagne", "Basilea Campagna", "Basel-Landschaft"]),
    ("BS", ["Βασιλεία-Πόλη", "Basel-Stadt", "Bâle-Ville", "Basilea Città", "Basel-Stadt"]),
    ("FR", ["Φρίμπουργκ", "Freiburg", "Fribourg", "Friburgo", "Fribourg"]),
    ("GE", ["Γενεύη", "Genf", "Genève", "Ginevra", "Geneva"]),
    ("GL", ["Γκλάρους", "Glarus", "Glaris", "Glarona", "Glarus"]),
    ("GR", ["Γκραουμπύντεν", "Graubünden", "Grisons", "Grigioni", "Graubünden"]),
    ("JU", ["Ζυρά", "Jura", "Jura", "Giura", "Jura"]),
    ("LU", ["Λουκέρνη", "Luzern", "Lucerne", "Lucerna", "Lucerne"]),
    ("NE", ["Νεσατέλ", "Neuenburg", "Neuchâtel", "Neuchâtel", "Neuchâtel"]),
    ("NW", ["Νίντβαλντεν", "Nidwalden", "Nidwald", "Nidvaldo", "Nidwalden"]),
    ("OW", ["Όμπβαλντεν", "Obwalden", "Obwald", "Obvaldo", "Obwalden"]),
    ("SG", ["Σανκτ Γκάλεν", "St. Gallen", "Saint-Gall", "San Gallo", "St. Gallen"]),
    ("SH", ["Σαφχάουζεν", "Schaffhausen", "Schaffhouse", "Sciaffusa", "Schaffhausen"]),
    ("SO", ["Σόλοτουρν", "Solothurn", "Soleure", "Soletta", "Solothurn"]),
    ("SZ", ["Σβυτς", "Schwyz", "Schwytz", "Svitto", "Schwyz"]),
    ("TG", ["Τουργκάου", "Thurgau", "Thurgovie", "Turgovia", "Thurgau"]),
    ("TI", ["Τιτσίνο", "Tessin", "Tessin", "Ticino", "Ticino"]),
    ("UR", ["Ούρι", "Uri", "Uri", "Uri", "Uri"]),
    ("VD", ["Βω", "Waadt", "Vaud", "Vaud", "Vaud"]),
    ("VS", ["Βαλαί", "Wallis", "Valais", "Vallese", "Valais"]),
    ("ZG", ["Τσουγκ", "Zug", "Zoug", "Zugo", "Zug"]),
    ("ZH", ["Ζυρίχη", "Zürich", "Zurich", "Zurigo", "Zurich"]),
];

/// Names of the public holidays (el, de, fr, it, en).
pub const NAMES: [(&str, [&str; 5]); 27] = [
    ("newyear", ["Πρωτοχρονιά", "Neujahr", "Nouvel An", "Capodanno", "New Year's Day"]),
    ("jan2", ["2 Ιανουαρίου", "Berchtoldstag", "Saint-Berchtold", "San Bertoldo", "Berchtold's Day"]),
    ("epiphany", ["Θεοφάνεια", "Dreikönigstag", "Épiphanie", "Epifania", "Epiphany"]),
    ("ne_republic", ["Ίδρυση της Δημοκρατίας", "Ausrufung der Republik", "Instauration de la République", "Istituzione della Repubblica", "Republic Day"]),
    ("clean_monday", ["Καθαρά Δευτέρα", "Reiner Montag", "Lundi pur", "Lunedì puro", "Clean Monday"]),
    ("joseph", ["Άγιος Ιωσήφ", "Josephstag", "Saint-Joseph", "San Giuseppe", "St Joseph's Day"]),
    ("mar25", ["25η Μαρτίου", "Griechischer Nationalfeiertag", "Fête nationale grecque", "Festa nazionale greca", "Greek Independence Day"]),
    ("fahrt", ["Näfelser Fahrt", "Näfelser Fahrt", "Näfelser Fahrt", "Näfelser Fahrt", "Näfelser Fahrt"]),
    ("good_friday", ["Μεγάλη Παρασκευή", "Karfreitag", "Vendredi saint", "Venerdì santo", "Good Friday"]),
    ("easter_monday", ["Δευτέρα του Πάσχα", "Ostermontag", "Lundi de Pâques", "Lunedì di Pasqua", "Easter Monday"]),
    ("may1", ["Πρωτομαγιά", "Tag der Arbeit", "Fête du travail", "Festa del lavoro", "Labour Day"]),
    ("ascension", ["Ανάληψη", "Auffahrt", "Ascension", "Ascensione", "Ascension Day"]),
    ("whit_monday", ["Αγίου Πνεύματος", "Pfingstmontag", "Lundi de Pentecôte", "Lunedì di Pentecoste", "Whit Monday"]),
    ("corpus", ["Corpus Christi", "Fronleichnam", "Fête-Dieu", "Corpus Domini", "Corpus Christi"]),
    ("ju_indep", ["Ανεξαρτησία του Ζυρά", "Fest der Unabhängigkeit", "Commémoration du plébiscite", "Festa dell’indipendenza", "Jura Independence Day"]),
    ("peter_paul", ["Πέτρου και Παύλου", "Peter und Paul", "Saints Pierre et Paul", "Santi Pietro e Paolo", "Saints Peter and Paul"]),
    ("aug1", ["Εθνική εορτή της Ελβετίας", "Bundesfeiertag", "Fête nationale", "Festa nazionale", "Swiss National Day"]),
    ("aug15", ["Δεκαπενταύγουστος", "Mariä Himmelfahrt", "Assomption", "Assunzione", "Assumption Day"]),
    ("ge_fast", ["Νηστεία της Γενεύης", "Genfer Bettag", "Jeûne genevois", "Digiuno ginevrino", "Geneva Fast"]),
    ("vd_fast", ["Δευτέρα της Ομοσπονδιακής Νηστείας", "Bettagsmontag", "Lundi du Jeûne fédéral", "Lunedì del Digiuno federale", "Federal Fast Monday"]),
    ("bruder_klaus", ["Bruder Klaus", "Bruderklausenfest", "Saint-Nicolas de Flüe", "San Nicolao della Flüe", "Bruder Klaus Day"]),
    ("oct28", ["28η Οκτωβρίου", "Ochi-Tag", "Jour du Non", "Giorno del No", "Ochi Day"]),
    ("allsaints", ["Αγίων Πάντων", "Allerheiligen", "Toussaint", "Ognissanti", "All Saints' Day"]),
    ("immaculate", ["Άμωμος Σύλληψη", "Mariä Empfängnis", "Immaculée Conception", "Immacolata", "Immaculate Conception"]),
    ("christmas", ["Χριστούγεννα", "Weihnachten", "Noël", "Natale", "Christmas Day"]),
    ("dec26", ["26 Δεκεμβρίου", "Stephanstag", "Saint-Étienne", "Santo Stefano", "St Stephen's Day"]),
    ("ge_restoration", ["Παλινόρθωση της Δημοκρατίας", "Wiederherstellung der Republik", "Restauration de la République", "Restaurazione della Repubblica", "Restoration of the Republic"]),
];

/// EDK school holidays 2027. Columns: canton, Christmas 2026/27, winter, spring, summer,
/// autumn, Christmas 2027/28. MMDD-MMDD, first and last day; "*" the dates vary by school or
/// region; "local" set by the communes; "-" not given; "+" joins two periods.
/// JU's autumn dates are starred because the open data gives a week later.
const EDK_YEAR: i32 = 2027;
const EDK: &str = "\
AG 1221-0101 local 0410-0425 0717-0808* 1002-1017* 1224-0109
AI 1221-0101 0130-0214* 0410-0425 0703-0815* 1002-1024* 1218-0102
AR 1221-0101 local 0410-0425 0710-0815 1009-1024 1218-0102
BE 1224-0108* local 0326-0425* 0703-0815 0925-1017* 1224-0109*
BL 1221-0101 0206-0221 0320-0404 0703-0815* 1002-1024* 1218-0102
BS 1221-0101 0206-0221 0320-0404 0703-0815 1002-1017 1218-0102
FR 1221-0101 0206-0214 0326-0411 0703-0825* 1016-1101 1218-0102
GE 1224-0108 0213-0221 0326-0411 0703-0825 1023-1031 1224-0109
GL 1224-0108 0130-0207 0401-0418 0703-0815 1009-1024 1224-0109
GR 1223-0105* local - - 1009-1024* 1223-0105*
JU 1224-0108 0213-0221 0326-0411 0703-0815 1002-1017* 1224-0109
LU 1221-0101 0130-0214 0326-0411 0703-0815 0925-1010 1218-0102
NE 1221-0101 0227-0307 0326-0411 0703-0815 1002-1017 1223-0109
NW 1221-0101 0130-0214 0326-0411 0703-0815 0925-1010 1218-0102
OW 1224-0106 0130-0214* 0326-0411 0626-0815* 0925-1024* 1224-0106
SG 1221-0101 local 0410-0425 0710-0815 1002-1024 1218-0102
SH 1224-0101 0130-0214 0417-0502 0710-0815 1002-1024 1224-0102
SO 1221-0101 0206-0221 0410-0425 0710-0815 1002-1024 1225-0109
SZ 1225-0106 0227-0307* 0501-0516 0710-0815* 1002-1017 1225-0106
TG 1221-0101 0130-0207 0326-0411+0506-0517 0710-0815 1009-1024 1218-0102
TI 1224-0106 0206-0214 0326-0404 0617-0829 1030-1107 1224-0109
UR 1224-0108 0227-0307 0501-0517 0703-0815 1002-1017 1224-0109
VD 1224-0108 0206-0214 0326-0411 0703-0822 1009-1024 1224-0109
VS 1221-0101* 0206-0307* 0326-0509* 0626-0818* 1009-1024* 1223-0109*
ZG 1221-0101 0206-0221 0417-0502 0703-0815 1002-1017 1223-0105
ZH 1221-0101 local 0424-0509* 0717-0822* 1009-1024* 1218-0102";

/// The EDK columns, as string keys.
const SCHOOL_KINDS: [&str; 6] = ["sch_christmas", "sch_winter", "sch_spring", "sch_summer", "sch_autumn", "sch_christmas"];

fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
}

/// Western Easter Sunday (Gregorian computus).
fn easter_west(y: i32) -> NaiveDate {
    let (a, b, c) = (y % 19, y / 100, y % 100);
    let (d, e) = (b / 4, b % 4);
    let g = (b - (b + 8) / 25 + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let l = (32 + 2 * e + 2 * (c / 4) - h - c % 4) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let n = h + l - 7 * m + 114;
    ymd(y, (n / 31) as u32, (n % 31 + 1) as u32)
}

/// Orthodox Easter Sunday in the Gregorian calendar (1900 to 2099).
fn easter_orthodox(y: i32) -> NaiveDate {
    let d = (19 * (y % 19) + 15) % 30;
    let e = (2 * (y % 4) + 4 * (y % 7) - d + 34) % 7;
    let n = d + e + 114;
    ymd(y, (n / 31) as u32, (n % 31 + 1) as u32) + Duration::days(13)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Holiday {
    pub date: NaiveDate,
    pub key: &'static str,
    /// Only in part of the canton, only half a day, or customary rather than official.
    pub partial: bool,
}

/// Public holidays of a region in one year, by date.
pub fn public(region: &str, y: i32) -> Vec<Holiday> {
    let mut out: Vec<Holiday> = Vec::new();
    let day = Duration::days;
    if region == GREECE {
        let e = easter_orthodox(y);
        for (date, key) in [
            (ymd(y, 1, 1), "newyear"),
            (ymd(y, 1, 6), "epiphany"),
            (e - day(48), "clean_monday"),
            (ymd(y, 3, 25), "mar25"),
            (e - day(2), "good_friday"),
            (e + day(1), "easter_monday"),
            (ymd(y, 5, 1), "may1"),
            (e + day(50), "whit_monday"),
            (ymd(y, 8, 15), "aug15"),
            (ymd(y, 10, 28), "oct28"),
            (ymd(y, 12, 25), "christmas"),
            (ymd(y, 12, 26), "dec26"),
        ] {
            out.push(Holiday { date, key, partial: false });
        }
        out.sort_by_key(|h| h.date);
        return out;
    }

    let e = easter_west(y);
    // The nth given weekday of a month.
    let nth = |m: u32, wd: Weekday, n: u8| NaiveDate::from_weekday_of_month_opt(y, m, wd, n).expect("valid date");
    // Glarus: the first Thursday of April, a week later if that is Maundy Thursday.
    let mut fahrt = nth(4, Weekday::Thu, 1);
    if fahrt == e - day(3) {
        fahrt += day(7);
    }
    let christmas = ymd(y, 12, 25).weekday();
    const ALL: &str = "AG AI AR BE BL BS FR GE GL GR JU LU NE NW OW SG SH SO SZ TG TI UR VD VS ZG ZH";
    const CATHOLIC: &str = "AI JU LU NW OW SZ TI UR VS ZG";
    // Date, name, cantons that have it, cantons that have it in part.
    let table: [(NaiveDate, &'static str, &str, &str); 23] = [
        (ymd(y, 1, 1), "newyear", ALL, ""),
        (ymd(y, 1, 2), "jan2", "BE GL JU LU NW OW SG SH SO TG VD VS ZG", "AG FR ZH"),
        (ymd(y, 1, 6), "epiphany", "SZ TI UR", ""),
        (ymd(y, 3, 1), "ne_republic", "NE", ""),
        (ymd(y, 3, 19), "joseph", "NW SZ TI UR VS", ""),
        (fahrt, "fahrt", "GL", ""),
        (e - day(2), "good_friday", "AG AI AR BE BL BS FR GE GL GR JU LU NE NW OW SG SH SO SZ TG UR VD ZG ZH", ""),
        (e + day(1), "easter_monday", "AI AR BE BL BS FR GE GL GR JU LU NE NW OW SG SH SO SZ TG TI UR VD VS ZG ZH", "AG"),
        (ymd(y, 5, 1), "may1", "BL BS JU NE SH TG TI ZH", "AG SO"),
        (e + day(39), "ascension", ALL, ""),
        (e + day(50), "whit_monday", "AI AR BE BL BS FR GE GL GR JU LU NE NW OW SG SH SO SZ TG TI UR VD VS ZG ZH", "AG"),
        (e + day(60), "corpus", CATHOLIC, "AG FR NE SO"),
        (ymd(y, 6, 23), "ju_indep", "JU", ""),
        (ymd(y, 6, 29), "peter_paul", "TI", ""),
        (ymd(y, 8, 1), "aug1", ALL, ""),
        (ymd(y, 8, 15), "aug15", CATHOLIC, "AG FR SO"),
        // Thursday after the first Sunday of September; Monday after the third.
        (nth(9, Weekday::Sun, 1) + day(4), "ge_fast", "GE", ""),
        (nth(9, Weekday::Sun, 3) + day(1), "vd_fast", "VD", ""),
        (ymd(y, 9, 25), "bruder_klaus", "OW", ""),
        (ymd(y, 11, 1), "allsaints", "AI GL JU LU NW OW SG SZ TI UR VS ZG", "AG FR GR SO"),
        (ymd(y, 12, 8), "immaculate", "AI LU NW OW SZ TI UR VS ZG", "AG FR"),
        (ymd(y, 12, 25), "christmas", ALL, ""),
        (ymd(y, 12, 26), "dec26", "AI AR BE BL BS FR GL GR LU NW OW SG SH SO SZ TG TI UR VS ZG ZH", "AG"),
    ];
    for (date, key, full, part) in table {
        // Both Appenzells skip 26 December when it would make three rest days in a row.
        if key == "dec26" && matches!(region, "AI" | "AR") && matches!(christmas, Weekday::Mon | Weekday::Fri) {
            continue;
        }
        let has = |list: &str| list.split(' ').any(|c| c == region);
        if has(full) || has(part) {
            out.push(Holiday { date, key, partial: has(part) });
        }
    }
    // Neuchâtel keeps 2 January and 26 December only on a Monday.
    if region == "NE" {
        for (date, key) in [(ymd(y, 1, 2), "jan2"), (ymd(y, 12, 26), "dec26")] {
            if date.weekday() == Weekday::Mon {
                out.push(Holiday { date, key, partial: false });
            }
        }
    }
    if region == "GE" {
        out.push(Holiday { date: ymd(y, 12, 31), key: "ge_restoration", partial: false });
    }
    out.sort_by_key(|h| h.date);
    out
}

#[derive(Clone, Debug)]
pub struct School {
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub kind: &'static str,
    /// The dates differ by school or commune.
    pub varies: bool,
}

/// One EDK cell: its periods, or None if "local" or "-".
fn edk_cell(cell: &str, column: usize) -> Option<Vec<School>> {
    if cell == "local" || cell == "-" {
        return None;
    }
    let varies = cell.ends_with('*');
    let date = |s: &str, y: i32| ymd(y, s[..2].parse().expect("month"), s[2..4].parse().expect("day"));
    Some(
        cell.trim_end_matches('*')
            .split('+')
            .map(|p| {
                let (a, b) = p.split_once('-').expect("start-end");
                let (ya, yb) = match column {
                    0 => (EDK_YEAR - 1, EDK_YEAR),
                    5 => (EDK_YEAR, EDK_YEAR + 1),
                    _ => (EDK_YEAR, EDK_YEAR),
                };
                School { start: date(a, ya), end: date(b, yb), kind: SCHOOL_KINDS[column], varies }
            })
            .collect(),
    )
}

/// School holidays of a region: every known period for a canton, or a year's for Greece.
pub fn school(region: &str, y: i32) -> Vec<School> {
    if region == GREECE {
        let e = easter_orthodox(y);
        let make = |start, end, kind| School { start, end, kind, varies: false };
        return vec![
            make(e - Duration::days(6), e + Duration::days(5), "sch_spring"),
            make(ymd(y, 6, 16), ymd(y, 9, 10), "sch_summer"),
            make(ymd(y, 12, 24), ymd(y + 1, 1, 7), "sch_christmas"),
        ];
    }
    let Some(row) = EDK.lines().find(|l| l.starts_with(region)) else {
        return Vec::new();
    };
    row.split(' ')
        .skip(1)
        .enumerate()
        .filter_map(|(i, cell)| edk_cell(cell, i))
        .flatten()
        .filter(|s| s.start.year() == y)
        .collect()
}

/// Whose holidays apply to travellers from an airport: Greece, or the airport's canton.
pub fn region_of(origin: &str) -> Option<&'static str> {
    let p = places::find(origin)?;
    match (p.origin, p.group, p.code) {
        (OriginKind::Home, Group::Greece, _) => Some(GREECE),
        (OriginKind::Home, _, "ZRH") => Some("ZH"),
        (OriginKind::Home, _, "GVA") => Some("GE"),
        (OriginKind::Home, _, "BSL") => Some("BS"),
        _ => None,
    }
}

fn weekend(d: NaiveDate) -> bool {
    matches!(d.weekday(), Weekday::Sat | Weekday::Sun)
}

/// A stretch of days: the public holidays on working days in it, and the leave it takes.
struct Span {
    keys: Vec<&'static str>,
    days: i64,
    leave: i64,
}

/// `partial` also counts holidays kept in only part of the canton.
fn span(region: &str, a: NaiveDate, b: NaiveDate, partial: bool) -> Span {
    let holidays: Vec<Holiday> = (a.year()..=b.year())
        .flat_map(|y| public(region, y))
        .filter(|h| h.date >= a && h.date <= b && !weekend(h.date) && (partial || !h.partial))
        .collect();
    let days = (b - a).num_days() + 1;
    let leave = a.iter_days().take(days as usize).filter(|d| !weekend(*d) && !holidays.iter().any(|h| h.date == *d)).count();
    Span { keys: holidays.iter().map(|h| h.key).collect(), days, leave: leave as i64 }
}

/// The school holiday a trip fits into, counting the weekends on either side.
fn school_for(region: &str, a: NaiveDate, b: NaiveDate) -> Option<School> {
    (a.year() - 1..=b.year()).flat_map(|y| school(region, y)).find(|s| {
        let (mut from, mut to) = (s.start, s.end);
        while weekend(from - Duration::days(1)) {
            from -= Duration::days(1);
        }
        while weekend(to + Duration::days(1)) {
            to += Duration::days(1);
        }
        a >= from && b <= to
    })
}

pub fn name(lang: Lang, key: &str) -> &'static str {
    NAMES.iter().find(|(k, _)| *k == key).map(|(_, n)| n[lang.index()]).unwrap_or("")
}

/// "4 days away, 1 day off work"
fn leave_text(lang: Lang, days: i64, leave: i64) -> String {
    let off = match leave {
        0 => t(lang, "leave_none").to_string(),
        1 => t(lang, "leave_one").to_string(),
        n => t(lang, "leave_many").replace("{n}", &n.to_string()),
    };
    format!("{}, {off}", t(lang, "days_away").replace("{n}", &days.to_string()))
}

/// The same for a trip from a home airport.
pub fn trip_text(lang: Lang, origin: &str, a: NaiveDate, b: NaiveDate) -> Option<String> {
    let s = span(region_of(origin)?, a, b, false);
    Some(leave_text(lang, s.days, s.leave))
}

/// The holiday lines on a fare card; empty when no holiday applies.
pub fn fare_note(lang: Lang, fare: &Fare) -> String {
    let Some(region) = region_of(&fare.origin) else {
        return String::new();
    };
    let mut out = String::new();
    let s = span(region, fare.depart, fare.return_date, false);
    if !s.keys.is_empty() {
        let names: Vec<_> = s.keys.iter().map(|k| name(lang, k)).collect();
        let _ = write!(
            out,
            r#"<div class="hol"><b>{}</b> {}</div>"#,
            esc(&names.join(", ")),
            esc(&leave_text(lang, s.days, s.leave))
        );
    }
    if let Some(sc) = school_for(region, fare.depart, fare.return_date) {
        let place = if region == GREECE { String::new() } else { format!(" ({region}{})", if sc.varies { "*" } else { "" }) };
        let _ = write!(out, r#"<div class="hol school">{}{place}</div>"#, esc(t(lang, "sch_holidays")));
    }
    out
}

/// Everything the finder needs, for the years its fares fall in.
pub fn finder_data(today: NaiveDate) -> serde_json::Value {
    let regions: serde_json::Map<_, _> = CANTONS
        .iter()
        .map(|(c, _)| *c)
        .chain([GREECE])
        .map(|r| {
            let years = today.year() - 1..=today.year() + 1;
            let p: Vec<_> = years.clone().flat_map(|y| public(r, y)).filter(|h| h.date >= today && !h.partial).map(|h| serde_json::json!([h.date, h.key])).collect();
            let s: Vec<_> = years.flat_map(|y| school(r, y)).filter(|s| s.end >= today).map(|s| serde_json::json!([s.start, s.end, s.varies])).collect();
            (r.to_string(), serde_json::json!({ "p": p, "s": s }))
        })
        .collect();
    let airports: serde_json::Map<_, _> = places::PLACES
        .iter()
        .filter_map(|p| region_of(p.code).map(|r| (p.code.to_string(), r.into())))
        .collect();
    serde_json::json!({ "greece": GREECE, "regions": regions, "airports": airports })
}

/// The best long weekend around a holiday: free days alone if they make three or more, or
/// four or more days for one day of leave, or five or more for two.
fn long_weekend(region: &str, holiday: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    for (leave, min_days) in [(0, 3), (1, 4), (2, 5)] {
        let mut best: Option<(i64, NaiveDate, NaiveDate)> = None;
        for before in 0..=9 {
            for after in 0..=9 {
                let (a, b) = (holiday - Duration::days(before), holiday + Duration::days(after));
                let s = span(region, a, b, true);
                if s.leave == leave && s.days >= min_days && best.is_none_or(|(d, _, _)| s.days > d) {
                    best = Some((s.days, a, b));
                }
            }
        }
        if let Some((_, a, b)) = best {
            return Some((a, b));
        }
    }
    None
}

/// One row of the holiday page: a stretch of days and the regions it applies to.
struct Row {
    start: NaiveDate,
    end: NaiveDate,
    leave: i64,
    keys: Vec<&'static str>,
    /// Region code, and whether one of the holidays is kept in only part of it.
    regions: Vec<(&'static str, bool)>,
}

fn rows(regions: &[&'static str], today: NaiveDate) -> Vec<Row> {
    let mut found: BTreeMap<(NaiveDate, NaiveDate, Vec<&'static str>), Row> = BTreeMap::new();
    for &region in regions {
        let mut seen = Vec::new();
        for h in (today.year()..=today.year() + 1).flat_map(|y| public(region, y)) {
            if h.date <= today || h.date > today + Duration::days(365) || weekend(h.date) {
                continue;
            }
            let Some((a, b)) = long_weekend(region, h.date) else { continue };
            if a <= today || seen.contains(&(a, b)) {
                continue;
            }
            seen.push((a, b));
            let s = span(region, a, b, true);
            let partial = (a.year()..=b.year()).flat_map(|y| public(region, y)).any(|x| x.partial && s.keys.contains(&x.key));
            found
                .entry((a, b, s.keys.clone()))
                .or_insert_with(|| Row { start: a, end: b, leave: s.leave, keys: s.keys, regions: Vec::new() })
                .regions
                .push((region, partial));
        }
    }
    found.into_values().collect()
}

/// The cheapest fares for a long weekend: trips that include its holiday and are at most two
/// days longer, one per destination.
fn fares_for<'a>(set: &'a FareSet, row: &Row) -> Vec<&'a Fare> {
    let max_days = (row.end - row.start).num_days() + 3;
    let mut fits: Vec<&Fare> = set
        .fares
        .iter()
        .filter(|f| f.depart > set.generated_on && (f.return_date - f.depart).num_days() < max_days)
        .filter(|f| !set.excluded_countries.contains(places::get(&f.destination).country()))
        .filter(|f| {
            region_of(&f.origin).is_some_and(|r| {
                row.regions.iter().any(|(c, _)| *c == r)
                    && span(r, f.depart, f.return_date, false).keys.iter().any(|k| row.keys.contains(k))
                    && f.depart >= row.start - Duration::days(3)
                    && f.return_date <= row.end + Duration::days(3)
            })
        })
        .collect();
    fits.sort_by_key(|f| (f.price_eur, f.depart));
    let mut seen = Vec::new();
    fits.retain(|f| {
        let new = !seen.contains(&f.destination);
        seen.push(f.destination.clone());
        new
    });
    fits.truncate(3);
    fits
}

/// The page a language's menu links to.
pub fn default_page(lang: Lang) -> &'static str {
    if lang == Lang::El { "holidays-greece.html" } else { "holidays-switzerland.html" }
}

/// The holiday page for Greece or Switzerland: its path in the language folder, and its HTML.
pub fn holiday_page(lang: Lang, set: &FareSet, greece: bool) -> (&'static str, String) {
    let today = set.generated_on;
    let year = if today.month() >= 10 { today.year() + 1 } else { today.year() }.to_string();
    let (rel, other, other_label, prefix) = if greece {
        ("holidays-greece.html", "holidays-switzerland.html", "grp_ch", "hol_gr")
    } else {
        ("holidays-switzerland.html", "holidays-greece.html", "grp_gr", "hol_ch")
    };
    let title = t(lang, &format!("{prefix}_title")).replace("{y}", &year);
    let intro = t(lang, &format!("{prefix}_intro"));
    let regions: Vec<&'static str> = if greece { vec![GREECE] } else { CANTONS.iter().map(|(c, _)| *c).collect() };

    let mut body = format!(
        r#"<h1>{}</h1>
<p class="lead">{}</p>
<p><a href="{other}">{} →</a></p>
<h2>{}</h2>
<p class="muted">{}</p>
"#,
        esc(&title),
        esc(intro),
        esc(&format!("{}: {}", t(lang, "nav_holidays"), t(lang, other_label))),
        esc(t(lang, "hol_long_weekends")),
        esc(t(lang, "hol_assume")),
    );
    let mut starred = false;
    for row in rows(&regions, today) {
        let names: Vec<_> = row.keys.iter().map(|k| name(lang, k)).collect();
        let place = if greece {
            String::new()
        } else if row.regions.len() == CANTONS.len() && row.regions.iter().all(|r| !r.1) {
            format!(r#"<p class="where">{}</p>"#, esc(t(lang, "all_cantons")))
        } else {
            starred |= row.regions.iter().any(|r| r.1);
            let list: Vec<_> = row.regions.iter().map(|(c, p)| format!("{c}{}", if *p { "*" } else { "" })).collect();
            format!(r#"<p class="where">{}</p>"#, list.join(" · "))
        };
        let _ = write!(
            body,
            r#"<section class="bridge"><div class="bridge-head"><h3>{}</h3><b>{}</b><span>{}</span></div>{place}"#,
            esc(&names.join(", ")),
            esc(&fmt_range(lang, row.start, row.end)),
            esc(&leave_text(lang, (row.end - row.start).num_days() + 1, row.leave)),
        );
        let fares = fares_for(set, &row);
        if !fares.is_empty() {
            body.push_str(r#"<div class="cards">"#);
            for f in fares {
                body.push_str(&fare_card(lang, f));
            }
            body.push_str("</div>");
        }
        body.push_str("</section>\n");
    }
    if starred {
        let _ = write!(body, r#"<p class="muted small">{}</p>"#, esc(t(lang, "hol_partial")));
    }

    if greece {
        let _ = write!(body, r#"<h2>{}</h2><ul class="links plain">"#, esc(t(lang, "sch_holidays")));
        for s in (today.year() - 1..=today.year() + 1).flat_map(|y| school(GREECE, y)).filter(|s| s.end >= today && s.start <= today + Duration::days(380)) {
            let _ = write!(body, "<li><b>{}</b> {}</li>", esc(t(lang, s.kind)), esc(&fmt_range(lang, s.start, s.end)));
        }
        let _ = write!(body, r#"</ul><p class="muted small">{}</p>"#, esc(t(lang, "sch_gr_source")));
    } else if today <= ymd(EDK_YEAR + 1, 1, 9) {
        let _ = write!(
            body,
            r#"<h2>{} {EDK_YEAR}</h2><div class="table"><table><thead><tr><th>{}</th>"#,
            esc(t(lang, "sch_holidays")),
            esc(t(lang, "canton"))
        );
        for (i, kind) in SCHOOL_KINDS.iter().enumerate() {
            let y = match i { 0 => format!(" {}/{}", EDK_YEAR - 1, EDK_YEAR % 100), 5 => format!(" {EDK_YEAR}/{}", (EDK_YEAR + 1) % 100), _ => String::new() };
            let _ = write!(body, "<th>{}{y}</th>", esc(t(lang, kind)));
        }
        body.push_str("</tr></thead><tbody>");
        for (code, names) in &CANTONS {
            let _ = write!(body, "<tr><th>{} <span>{code}</span></th>", esc(names[lang.index()]));
            let row = EDK.lines().find(|l| l.starts_with(code)).unwrap_or_default();
            for (i, cell) in row.split(' ').skip(1).enumerate() {
                let text = match edk_cell(cell, i) {
                    Some(list) => list
                        .iter()
                        .map(|s| {
                            let d = |x: NaiveDate| format!("{}.{}.", x.day(), x.month());
                            format!("{} – {}{}", d(s.start), d(s.end), if s.varies { "*" } else { "" })
                        })
                        .collect::<Vec<_>>()
                        .join("<br>"),
                    None if cell == "local" => esc(t(lang, "sch_local")),
                    None => "–".into(),
                };
                let _ = write!(body, "<td>{text}</td>");
            }
            body.push_str("</tr>");
        }
        let _ = write!(body, r#"</tbody></table></div><p class="muted small">{}</p>"#, esc(t(lang, "sch_ch_source")));
    }
    let _ = write!(body, r#"<p class="muted small">{}</p>"#, esc(t(lang, "hol_check")));
    (rel, page(lang, set, rel, &title, intro, &body))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date_of(region: &str, y: i32, key: &str) -> Option<NaiveDate> {
        public(region, y).into_iter().find(|h| h.key == key).map(|h| h.date)
    }

    #[test]
    fn easter_dates() {
        for (y, west, east) in [(2024, (3, 31), (5, 5)), (2025, (4, 20), (4, 20)), (2026, (4, 5), (4, 12)), (2027, (3, 28), (5, 2)), (2028, (4, 16), (4, 16))] {
            assert_eq!(easter_west(y), ymd(y, west.0, west.1));
            assert_eq!(easter_orthodox(y), ymd(y, east.0, east.1));
        }
    }

    #[test]
    fn cantonal_rules() {
        assert_eq!(date_of("GE", 2027, "ge_fast"), Some(ymd(2027, 9, 9)));
        assert_eq!(date_of("VD", 2027, "vd_fast"), Some(ymd(2027, 9, 20)));
        assert_eq!(date_of("GL", 2027, "fahrt"), Some(ymd(2027, 4, 1)));
        assert_eq!(date_of("GL", 2026, "fahrt"), Some(ymd(2026, 4, 9))); // 2 April is Maundy Thursday
        assert_eq!(date_of("VS", 2027, "good_friday"), None);
        assert_eq!(date_of("AR", 2026, "dec26"), None); // Christmas is a Friday
        assert_eq!(date_of(GREECE, 2027, "clean_monday"), Some(ymd(2027, 3, 15)));
    }

    #[test]
    fn long_weekends_and_leave() {
        let asc = ymd(2027, 5, 6);
        assert_eq!(long_weekend("ZH", asc), Some((asc, ymd(2027, 5, 9))));
        assert_eq!(span("ZH", asc, ymd(2027, 5, 9), false).leave, 1);
        // Easter: Good Friday to Easter Monday, no leave.
        assert_eq!(long_weekend("ZH", ymd(2027, 3, 26)), Some((ymd(2027, 3, 26), ymd(2027, 3, 29))));
        // Valais has only the Monday.
        assert_eq!(long_weekend("VS", ymd(2027, 3, 29)), Some((ymd(2027, 3, 27), ymd(2027, 3, 29))));
    }

    #[test]
    fn school_holidays() {
        for (c, _) in CANTONS {
            assert!(school(c, 2027).len() >= 2, "{c}");
        }
        assert_eq!(EDK.lines().count(), 26);
        assert!(EDK.lines().all(|l| l.split(' ').count() == 7));
        // The weekend before a Monday start counts; a trip that runs over does not.
        assert!(school_for("BS", ymd(2027, 7, 3), ymd(2027, 7, 17)).is_some());
        assert!(school_for("BS", ymd(2027, 8, 10), ymd(2027, 8, 18)).is_none());
        assert!(school_for(GREECE, ymd(2027, 1, 2), ymd(2027, 1, 7)).is_some());
    }
}
