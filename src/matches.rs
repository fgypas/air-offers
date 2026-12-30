//! Match trips: European games of Greek and Swiss clubs, with flights around each match.
//!
//! Football and ice hockey come from OpenLigaDB (openligadb.de, community-kept, ODbL 1.0:
//! free also for commercial use, credit required). Basketball is `data/matches-manual.json`,
//! kept by hand. Only games that need a flight are of interest, so domestic leagues are left out.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::time::Duration as StdDuration;

use chrono::{DateTime, Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::fares::{Fare, FareSet};
use crate::holidays;
use crate::i18n::{fmt_date, fmt_eur, fmt_range, t, Lang};
use crate::places::{self, OriginKind, PLACES};
use crate::routes::fare_card;
use crate::site::{esc, page, trust_note};
use crate::writer::weekday;

const API: &str = "https://api.openligadb.de/getmatchdata";
/// How many days ahead matches are shown and searched: as far as fares usually reach.
pub const DAYS_AHEAD: i64 = 180;

/// Competition key, name, sport key, and its OpenLigaDB names ("{y}" is the season's year).
const COMPETITIONS: [(&str, &str, &str, &[&str]); 6] = [
    ("ucl", "Champions League", "football", &["ucl", "ucl{y}"]),
    ("uel", "Europa League", "football", &["uel{y}", "uel"]),
    ("uecl", "Conference League", "football", &["uecl{y}", "uecl"]),
    ("chl", "Champions Hockey League", "hockey", &["CHL"]),
    ("euroleague", "EuroLeague", "basketball", &[]),
    ("eurocup", "EuroCup", "basketball", &[]),
];

/// A club people follow.
pub struct Team {
    pub slug: &'static str,
    pub sport: &'static str,
    name: &'static str,
    greek: &'static str,
    /// Home airport.
    airport: &'static str,
    /// Its names in the match data.
    aliases: &'static [&'static str],
}

macro_rules! team {
    ($slug:literal, $sport:literal, $name:literal, $greek:literal, $airport:literal, [$($a:literal),*]) => {
        Team { slug: $slug, sport: $sport, name: $name, greek: $greek, airport: $airport, aliases: &[$name, $($a),*] }
    };
}

const TEAMS: &[Team] = &[
    team!("olympiacos-basketball", "basketball", "Olympiacos", "Ολυμπιακός", "ATH", []),
    team!("panathinaikos-basketball", "basketball", "Panathinaikos", "Παναθηναϊκός", "ATH", []),
    team!("paok-basketball", "basketball", "PAOK", "ΠΑΟΚ", "SKG", []),
    team!("aris-basketball", "basketball", "Aris", "Άρης", "SKG", []),
    team!("olympiacos-football", "football", "Olympiacos", "Ολυμπιακός", "ATH", ["Olympiakos Piräus", "Olympiakos"]),
    team!("panathinaikos-football", "football", "Panathinaikos", "Παναθηναϊκός", "ATH", ["Panathinaikos FC", "Panathinaikos Athen"]),
    team!("aek-football", "football", "AEK Athens", "ΑΕΚ", "ATH", ["AEK Athen"]),
    team!("paok-football", "football", "PAOK", "ΠΑΟΚ", "SKG", ["PAOK Saloniki", "PAOK Thessaloniki", "PAOK FC"]),
    team!("aris-football", "football", "Aris", "Άρης", "SKG", ["Aris Saloniki", "Aris Thessaloniki"]),
    team!("ofi-football", "football", "OFI Crete", "ΟΦΗ", "HER", ["OFI Kreta"]),
    team!("basel-football", "football", "FC Basel", "Βασιλεία", "BSL", ["FC Basel 1893"]),
    team!("young-boys-football", "football", "Young Boys", "Γιουνγκ Μπόις", "ZRH", ["BSC Young Boys", "Young Boys Bern", "BSC Young Boys Bern"]),
    team!("zurich-football", "football", "FC Zürich", "Ζυρίχη", "ZRH", []),
    team!("lugano-football", "football", "FC Lugano", "Λουγκάνο", "ZRH", []),
    team!("thun-football", "football", "FC Thun", "Τουν", "ZRH", []),
    team!("st-gallen-football", "football", "FC St. Gallen", "Σεντ Γκάλεν", "ZRH", ["FC St. Gallen 1879"]),
    team!("luzern-football", "football", "FC Luzern", "Λουκέρνη", "ZRH", []),
    team!("servette-football", "football", "Servette", "Σερβέτ", "GVA", ["Servette FC", "Servette Genf"]),
    team!("lausanne-football", "football", "Lausanne-Sport", "Λωζάννη", "GVA", ["FC Lausanne-Sport", "FC Lausanne Sport"]),
    team!("sion-football", "football", "FC Sion", "Σιόν", "GVA", []),
    team!("zsc-lions-hockey", "hockey", "ZSC Lions", "ZSC Lions", "ZRH", ["ZSC Lions Zürich"]),
    team!("davos-hockey", "hockey", "HC Davos", "HC Davos", "ZRH", []),
    team!("zug-hockey", "hockey", "EV Zug", "EV Zug", "ZRH", []),
    team!("bern-hockey", "hockey", "SC Bern", "SC Bern", "ZRH", []),
    team!("fribourg-hockey", "hockey", "Fribourg-Gottéron", "Fribourg-Gottéron", "GVA", ["HC Fribourg-Gottéron"]),
    team!("geneve-servette-hockey", "hockey", "Genève-Servette", "Genève-Servette", "GVA", ["Genève-Servette HC"]),
    team!("lausanne-hockey", "hockey", "Lausanne HC", "Lausanne HC", "GVA", ["HC Lausanne"]),
    team!("lugano-hockey", "hockey", "HC Lugano", "HC Lugano", "ZRH", []),
];

/// Other clubs: name in the match data, name shown ("" if the same), and the airport to fly to
/// (one of `PLACES`, or an IATA city code). Clubs not listed are reported by `fetch`.
const CLUBS: &[(&str, &str, &str)] = &[
    // Champions League
    ("AS Rom", "AS Roma", "FCO"), ("Aston Villa", "", "BHX"), ("Atletico Madrid", "Atlético Madrid", "MAD"),
    ("Borussia Dortmund", "", "DUS"), ("Como 1907", "Como", "MXP"), ("FC Arsenal", "Arsenal", "LHR"),
    ("FC Barcelona", "", "BCN"), ("FC Bayern München", "Bayern", "MUC"), ("FC Brügge", "Club Brugge", "BRU"),
    ("FC Liverpool", "Liverpool", "LPL"), ("FC Porto", "", "OPO"), ("FK Bodö/Glimt", "Bodø/Glimt", "BOO"),
    ("Fenerbahçe SK", "Fenerbahçe", "IST"), ("Feyenoord Rotterdam", "Feyenoord", "AMS"),
    ("Galatasaray Istanbul", "Galatasaray", "IST"), ("Inter Mailand", "Inter", "MXP"), ("LASK", "", "VIE"),
    ("Lille OSC", "Lille", "LIL"), ("Manchester City", "", "MAN"), ("Manchester United FC", "Manchester United", "MAN"),
    ("PSV Eindhoven", "PSV", "EIN"), ("Paris St. Germain", "Paris Saint-Germain", "CDG"), ("RB Leipzig", "", "LEJ"),
    ("RC Lens", "Lens", "LIL"), ("Real Betis", "", "SVQ"), ("Real Madrid", "", "MAD"), ("SSC Napoli", "Napoli", "NAP"),
    ("Slavia Prag", "Slavia Praha", "PRG"), ("Slovan Bratislava", "", "BTS"), ("Sporting CP", "", "LIS"),
    ("VfB Stuttgart", "", "STR"), ("Viking", "Viking FK", "SVG"), ("Villarreal CF", "Villarreal", "VLC"),
    // Europa League
    ("AC Mailand", "AC Milan", "MXP"), ("AFC Bournemouth", "Bournemouth", "LHR"), ("AZ Alkmaar", "", "AMS"),
    ("Bayer 04 Leverkusen", "Bayer Leverkusen", "CGN"), ("Benfica Lissabon", "Benfica", "LIS"),
    ("Besiktas Istanbul", "Beşiktaş", "IST"), ("Celta Vigo", "", "VGO"), ("Celtic Glasgow", "Celtic", "GLW"),
    ("Crystal Palace FC", "Crystal Palace", "LHR"), ("Dinamo Zagreb", "", "ZAG"), ("FC Ararat-Armenia", "Ararat-Armenia", "EVN"),
    ("FC Red Bull Salzburg", "RB Salzburg", "SZG"), ("Ferencváros Budapest", "Ferencváros", "BUD"),
    ("Jagiellonia Bialystok", "Jagiellonia", "WAW"), ("Juventus Turin", "Juventus", "TRN"), ("Lech Poznan", "Lech Poznań", "POZ"),
    ("Levski Sofia", "", "SOF"), ("Lillestrøm SK", "Lillestrøm", "OSL"), ("NEC Nijmegen", "", "EIN"), ("NK Celje", "Celje", "LJU"),
    ("Olympique Lyon", "", "LYS"), ("Olympique Marseille", "", "MRS"), ("Omonia Nikosia", "Omonia", "LCA"),
    ("RSC Anderlecht", "Anderlecht", "BRU"), ("Real Sociedad", "", "BIO"), ("SC União Torreense", "Torreense", "LIS"),
    ("SK Puntigamer Sturm Graz", "Sturm Graz", "GRZ"), ("Sparta Prag", "Sparta Praha", "PRG"), ("Stade Rennes", "Rennes", "RNS"),
    ("Sunderland AFC", "Sunderland", "NCL"), ("TSG Hoffenheim", "Hoffenheim", "FRA"),
    ("Union Saint-Gilloise", "", "BRU"), ("Viktoria Pilsen", "Viktoria Plzeň", "PRG"),
    // Conference League
    ("AGF Aarhus", "AGF", "AAR"), ("AS Monaco", "Monaco", "NCE"), ("Ajax Amsterdam", "Ajax", "AMS"),
    ("Atalanta Bergamo", "Atalanta", "MXP"), ("Borac Banja Luka", "", "BNX"), ("Brann", "", "BGO"),
    ("Brighton & Hove Albion F.C.", "Brighton", "LHR"), ("FC Getafe", "Getafe", "MAD"),
    ("FC Iberia 1999 Tiflis", "Iberia 1999", "TBS"), ("FC Kopenhagen", "FC København", "CPH"),
    ("FC Midtjylland", "", "BLL"), ("FC Nordsjaelland", "FC Nordsjælland", "CPH"), ("FC Twente Enschede", "FC Twente", "AMS"),
    ("FK Jablonec", "Jablonec", "PRG"), ("FK Kairat", "Kairat", "ALA"), ("FK Kauno Žalgiris", "Kauno Žalgiris", "KUN"),
    ("Hajduk Split", "", "SPU"), ("Heart of Midlothian FC", "Hearts", "EDI"), ("Inter Club d'Escaldes", "", "BCN"),
    ("KAA Gent", "", "BRU"), ("KF Egnatia", "Egnatia", "TIA"), ("KuPS Kuopio", "KuPS", "KUO"), ("Lincoln Red Imps", "", "GIB"),
    ("Mjällby AIF", "Mjällby", "KLR"), ("Paphos FC", "Pafos", "PFO"), ("Riga FC", "", "RIX"),
    ("Roter Stern Belgrad", "Crvena Zvezda", "BEG"), ("SC Freiburg", "", "BSL"), ("Sporting Braga", "Braga", "OPO"),
    ("Trabzonspor", "", "TZX"), ("Universitatea Craiova", "", "CRA"), ("VV Sint-Truiden", "Sint-Truiden", "BRU"),
    ("ZSKA Sofia", "CSKA Sofia", "SOF"),
    // Champions Hockey League
    ("Adler Mannheim", "", "FRA"), ("Bordeaux Boxers", "Boxers de Bordeaux", "BOD"), ("Bílí Tygri Liberec", "Bílí Tygři Liberec", "PRG"),
    ("Dynamo Pardubice", "", "PRG"), ("EC Red Bull Salzburg", "RB Salzburg", "SZG"), ("Eisbären Berlin", "", "BER"),
    ("Frölunda Gothenburg", "Frölunda", "GOT"), ("GKS Tychy", "", "KTW"), ("Graz99ers", "", "GRZ"),
    ("HC Pilsen", "Škoda Plzeň", "PRG"), ("HK Nitra", "", "BTS"), ("Herning Blue Fox", "", "BLL"), ("KAC Klagenfurt", "", "KLU"),
    ("KooKoo Kouvola", "KooKoo", "HEL"), ("Kölner Haie", "", "CGN"), ("Rögle Ängelholm", "Rögle", "CPH"),
    ("SaiPa Lappeenranta", "SaiPa", "HEL"), ("Skellefteå AIK", "", "SFT"), ("Storhamar Hamar", "Storhamar", "OSL"),
    ("Tappara Tampere", "Tappara", "TMP"), ("Växjö Lakers", "", "VXO"),
    // EuroCup and EuroLeague (names used in the hand-kept file)
    ("Balkan Botevgrad", "", "SOF"), ("Hapoel Jerusalem", "", "TLV"), ("Riga Zelli", "", "RIX"), ("Roma Basketball", "", "FCO"),
    ("Anadolu Efes", "", "IST"), ("ASVEL", "", "LYS"), ("Baskonia", "", "BIO"), ("Bayern", "", "MUC"), ("Beşiktaş", "", "IST"),
    ("Crvena Zvezda", "", "BEG"), ("Dubai Basketball", "", "DXB"), ("Fenerbahçe", "", "IST"), ("Hapoel Tel Aviv", "", "TLV"),
    ("Maccabi Tel Aviv", "", "TLV"), ("Olimpia Milano", "", "MXP"), ("Paris Basketball", "", "CDG"), ("Partizan", "", "BEG"),
    ("Valencia Basket", "", "VLC"), ("Virtus Bologna", "", "BLQ"), ("Žalgiris", "", "KUN"),
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Match {
    pub date: NaiveDate,
    /// A key of `COMPETITIONS`.
    pub competition: String,
    pub home: String,
    pub away: String,
    /// Where to fly to, for games not played in the home club's city.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub airport: Option<String>,
}

/// data/matches.json and data/matches-manual.json.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct MatchFile {
    pub source: String,
    pub license: String,
    pub matches: Vec<Match>,
}

fn competition(key: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static [&'static str])> {
    COMPETITIONS.iter().find(|c| c.0 == key)
}

fn team(sport: &str, name: &str) -> Option<&'static Team> {
    TEAMS.iter().find(|x| x.sport == sport && x.aliases.contains(&name))
}

impl Team {
    fn label(&self, lang: Lang) -> &'static str {
        if lang == Lang::El { self.greek } else { self.name }
    }
}

impl Match {
    fn sport(&self) -> &'static str {
        competition(&self.competition).map_or("", |c| c.2)
    }

    fn teams(&self) -> impl Iterator<Item = &'static Team> {
        [team(self.sport(), &self.home), team(self.sport(), &self.away)].into_iter().flatten()
    }

    /// The airport for the match, if the home club is known.
    pub fn destination(&self) -> Option<&str> {
        self.airport
            .as_deref()
            .or_else(|| team(self.sport(), &self.home).map(|x| x.airport))
            .or_else(|| CLUBS.iter().find(|c| c.0 == self.home).map(|c| c.2))
    }

    fn club(&self, lang: Lang, name: &str) -> String {
        match (team(self.sport(), name), CLUBS.iter().find(|c| c.0 == name)) {
            (Some(x), _) => x.label(lang).into(),
            (_, Some((n, shown, _))) => if shown.is_empty() { n } else { shown }.to_string(),
            _ => name.into(),
        }
    }

    /// The followed club its fans fly abroad with; none for a home game or a derby.
    fn travelling(&self) -> Option<&'static Team> {
        let club = team(self.sport(), &self.away)?;
        let dest = places::find(self.destination()?)?;
        (dest.country() != places::get(club.airport).country()).then_some(club)
    }

    /// The airports fans may fly from: every home airport in the other country, and for away
    /// games those of their own country too.
    pub fn origins(&self) -> Vec<&'static str> {
        let Some(dest) = self.destination() else { return Vec::new() };
        let country = places::find(dest).map_or("", |p| p.country());
        PLACES.iter().filter(|p| p.origin == OriginKind::Home && p.country() != country).map(|p| p.code).collect()
    }

    /// Arrive the day before at the latest, stay the night of the match, a few days at most.
    pub fn fits(&self, f: &Fare) -> bool {
        let (before, after) = ((self.date - f.depart).num_days(), (f.return_date - self.date).num_days());
        self.destination() == Some(f.destination.as_str())
            && self.origins().contains(&f.origin.as_str())
            && (1..=3).contains(&before)
            && (1..=4).contains(&after)
    }

    pub fn upcoming(&self, today: NaiveDate) -> bool {
        self.date > today + Duration::days(1) && self.date <= today + Duration::days(DAYS_AHEAD)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiMatch {
    #[serde(rename = "matchDateTimeUTC")]
    utc: Option<String>,
    team1: Option<ApiTeam>,
    team2: Option<ApiTeam>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiTeam {
    team_name: Option<String>,
}

/// The followed clubs' games in one OpenLigaDB answer, and hosts of coming games missing from
/// `CLUBS`.
fn parse(body: &str, key: &str, today: NaiveDate) -> Result<(Vec<Match>, BTreeSet<String>), String> {
    let list: Vec<ApiMatch> = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let (mut out, mut unknown) = (Vec::new(), BTreeSet::new());
    for m in list {
        let name = |x: Option<ApiTeam>| x.and_then(|x| x.team_name).map(|n| n.trim().to_string());
        let (Some(utc), Some(home), Some(away)) = (m.utc, name(m.team1), name(m.team2)) else { continue };
        // An hour ahead of UTC: the date in Central Europe, where evening games stay on their day.
        let Ok(when) = DateTime::parse_from_rfc3339(&utc) else { continue };
        let m = Match {
            date: (when + Duration::hours(1)).date_naive(),
            competition: key.into(),
            home,
            away,
            airport: None,
        };
        if m.teams().next().is_none() {
            continue;
        }
        if m.destination().is_none() && m.date >= today {
            unknown.insert(m.home.clone());
        }
        out.push(m);
    }
    Ok((out, unknown))
}

/// This season's games. A competition that cannot be read keeps the games saved before.
pub async fn fetch(today: NaiveDate, saved: &MatchFile) -> MatchFile {
    let season = if today.month() >= 7 { today.year() } else { today.year() - 1 };
    let http = reqwest::Client::builder()
        .timeout(StdDuration::from_secs(30))
        .user_agent("flight-offers-site/1.0")
        .build()
        .expect("HTTP client");
    let mut all = Vec::new();
    for (key, name, _, shortcuts) in COMPETITIONS.iter().filter(|c| !c.3.is_empty()) {
        let mut best: Option<Vec<Match>> = None;
        for shortcut in *shortcuts {
            let url = format!("{API}/{}/{season}", shortcut.replace("{y}", &season.to_string()));
            let answer = async { http.get(&url).send().await?.error_for_status()?.text().await }.await;
            match answer.map_err(|e| e.without_url().to_string()).and_then(|b| parse(&b, key, today)) {
                Ok((list, unknown)) => {
                    for club in unknown {
                        // Shown on the workflow's page: the club needs a line in CLUBS.
                        println!("::warning::matches: add \"{club}\" ({name}) to CLUBS in src/matches.rs");
                    }
                    if best.as_ref().is_none_or(|b| list.len() > b.len()) {
                        best = Some(list);
                    }
                }
                Err(e) => eprintln!("fetch: matches, {name}: {e}"),
            }
            tokio::time::sleep(StdDuration::from_millis(300)).await;
        }
        let kept = || saved.matches.iter().filter(|m| m.competition == *key).cloned().collect::<Vec<_>>();
        all.extend(best.filter(|b| !b.is_empty()).unwrap_or_else(kept));
    }
    all.sort_by(|a, b| (a.date, &a.home).cmp(&(b.date, &b.home)));
    all.dedup();
    MatchFile {
        source: "OpenLigaDB (https://www.openligadb.de), games of Greek and Swiss clubs".into(),
        license: "Open Database License (ODbL) 1.0, https://opendatacommons.org/licenses/odbl/1-0/".into(),
        matches: all,
    }
}

/// The fares to show for a match: the cheapest from each airport, three at most. Away games
/// start with the club's own airport, then its country: that is where most of its fans are.
fn fares_for<'a>(set: &'a FareSet, m: &Match) -> Vec<&'a Fare> {
    let mut fits: Vec<&Fare> = set.match_fares.iter().chain(&set.fares).filter(|f| f.depart > set.generated_on && m.fits(f)).collect();
    fits.sort_by_key(|f| (f.price_eur, f.depart));
    let mut seen = Vec::new();
    fits.retain(|f| {
        let new = !seen.contains(&f.origin);
        seen.push(f.origin.clone());
        new
    });
    if let Some(club) = m.travelling() {
        let country = places::get(club.airport).country();
        fits.sort_by_key(|f| (f.origin != club.airport, places::get(&f.origin).country() != country, f.price_eur));
    }
    fits.truncate(3);
    fits
}

/// A search on Aviasales for the night before to the day after the match.
fn search_button(lang: Lang, set: &FareSet, m: &Match, origin: &str, dest: &str) -> String {
    let (a, b) = (m.date - Duration::days(1), m.date + Duration::days(1));
    let (o, d) = (places::get(origin), places::get(dest));
    let mut url = format!(
        "https://www.aviasales.com/search/{}{}{}{}1",
        crate::travelpayouts::api_code(o),
        a.format("%d%m"),
        crate::travelpayouts::api_code(d),
        b.format("%d%m")
    );
    if let Some(marker) = &set.marker {
        let _ = write!(url, "?marker={marker}");
    }
    format!(
        r#"<p class="search"><a class="button" href="{}" rel="nofollow sponsored noopener" target="_blank">{}</a> <span class="muted small">{} – {}, {}</span></p>"#,
        esc(&url),
        esc(t(lang, "match_search")),
        esc(o.name(lang)),
        esc(d.name(lang)),
        esc(&fmt_range(lang, a, b)),
    )
}

fn match_section(lang: Lang, set: &FareSet, m: &Match) -> String {
    let dest = m.destination().expect("checked in shown()");
    // The travelling club's own airport for away games; Zurich or Athens for home games.
    let origins = m.origins();
    let from = m.travelling().map(|x| x.airport).or_else(|| origins.iter().copied().find(|o| matches!(*o, "ZRH" | "ATH")));
    let mut out = format!(
        r#"<section class="bridge" id="m{}"><div class="bridge-head"><h3>{} – {}</h3><b>{} {}</b><span>{} · {}</span></div>
<p class="where">✈ {}"#,
        m.date,
        esc(&m.club(lang, &m.home)),
        esc(&m.club(lang, &m.away)),
        weekday(lang, m.date),
        esc(&fmt_date(lang, m.date)),
        esc(t(lang, m.sport())),
        esc(competition(&m.competition).map_or("", |c| c.1)),
        esc(places::get(dest).name(lang)),
    );
    if let Some(text) = from.and_then(|o| holidays::trip_text(lang, o, m.date - Duration::days(1), m.date + Duration::days(1))) {
        let _ = write!(out, " · {}", esc(&text));
    }
    out.push_str("</p>");
    let fares = fares_for(set, m);
    let own_found = fares.iter().any(|f| Some(f.origin.as_str()) == from);
    // The search from the fans' own airport comes before fares from elsewhere.
    if let (Some(o), false) = (from, own_found) {
        out.push_str(&search_button(lang, set, m, o, dest));
    }
    if !fares.is_empty() {
        out.push_str(r#"<div class="cards">"#);
        for f in fares {
            out.push_str(&fare_card(lang, f));
        }
        out.push_str("</div>");
    }
    out.push_str("</section>\n");
    out
}

/// Upcoming games that can be shown: a known place, and no travel warning for it.
fn shown<'a>(set: &FareSet, matches: &'a [Match]) -> Vec<&'a Match> {
    let mut list: Vec<&Match> = matches
        .iter()
        .filter(|m| m.upcoming(set.generated_on) && m.teams().next().is_some())
        .filter(|m| {
            m.destination().and_then(places::find).is_some_and(|p| !set.excluded_countries.contains(p.country()))
        })
        .collect();
    list.sort_by_key(|m| m.date);
    list
}

/// Away games first, for fans flying abroad; then home games, for fans who live abroad.
fn sections(lang: Lang, set: &FareSet, games: &[&Match]) -> String {
    let (away, home): (Vec<&Match>, Vec<&Match>) = games.iter().partition(|m| m.travelling().is_some());
    let mut out = String::new();
    if games.is_empty() {
        let _ = write!(out, r#"<p class="empty">{}</p>"#, esc(t(lang, "match_none")));
    }
    for (list, title, text) in [(away, "match_away", "match_away_text"), (home, "match_home", "match_home_text")] {
        if list.is_empty() {
            continue;
        }
        let _ = write!(out, "<h2>{}</h2>\n<p class=\"muted\">{}</p>\n", esc(t(lang, title)), esc(t(lang, text)));
        for m in list {
            out.push_str(&match_section(lang, set, m));
        }
    }
    out
}

/// The next away games of clubs from these countries, as links to the team pages, with the
/// lowest fare from `origin` (or from the club's own airport). `prefix` leads to the language
/// folder. Empty when there are none.
pub fn away_links(lang: Lang, set: &FareSet, matches: &[Match], countries: &[&str], origin: Option<&str>, prefix: &str) -> String {
    let mut items = String::new();
    let mut games: Vec<_> = shown(set, matches)
        .into_iter()
        .filter_map(|m| Some((m, m.travelling()?)))
        .filter(|(_, c)| countries.contains(&places::get(c.airport).country()))
        .collect();
    // On an airport's page, the clubs of that city first.
    games.sort_by_key(|(m, c)| (origin.is_some_and(|o| o != c.airport), m.date));
    for (m, club) in games.into_iter().take(9) {
        let from = origin.unwrap_or(club.airport);
        let price = fares_for(set, m)
            .iter()
            .find(|f| f.origin == from)
            .map(|f| t(lang, "from_price").replace("{p}", &fmt_eur(lang, f.price_eur)))
            .unwrap_or_default();
        let _ = write!(
            items,
            r##"<li><a href="{prefix}teams/{}.html#m{}"><span>{} – {}<small>{} · {}</small></span><span class="from">{}</span></a></li>"##,
            club.slug,
            m.date,
            esc(&m.club(lang, &m.home)),
            esc(&m.club(lang, &m.away)),
            esc(&fmt_date(lang, m.date)),
            esc(t(lang, m.sport())),
            esc(&price),
        );
    }
    if items.is_empty() {
        return items;
    }
    format!(
        r#"<h2 class="section">{}</h2><ul class="links games">{items}</ul><p><a href="{prefix}match-trips.html">{} →</a></p>"#,
        esc(t(lang, "match_follow")),
        esc(t(lang, "match_all")),
    )
}

fn notes(lang: Lang) -> String {
    format!(
        r#"<p class="muted small">{}</p>
<p class="muted small">{} <a href="https://www.openligadb.de" rel="noopener">OpenLigaDB</a>, <a href="https://opendatacommons.org/licenses/odbl/1-0/" rel="noopener">ODbL 1.0</a>.</p>"#,
        esc(t(lang, "match_note")),
        esc(t(lang, "match_source")),
    )
}

/// A page to write: its path in the language folder, its HTML, and whether to list it for search.
pub struct MatchPage {
    pub rel: String,
    pub html: String,
    pub listed: bool,
}

pub fn pages(lang: Lang, set: &FareSet, matches: &[Match]) -> Vec<MatchPage> {
    let list = shown(set, matches);
    // Teams with games this season, those with upcoming ones first.
    let mut teams: BTreeMap<usize, Vec<&Match>> = BTreeMap::new();
    for (i, x) in TEAMS.iter().enumerate() {
        if matches.iter().any(|m| m.teams().any(|y| y.slug == x.slug)) {
            teams.insert(i, list.iter().copied().filter(|m| m.teams().any(|y| y.slug == x.slug)).collect());
        }
    }
    let mut chips = String::new();
    for sport in ["football", "basketball", "hockey"] {
        let links: String = teams
            .iter()
            .filter(|(i, games)| TEAMS[**i].sport == sport && !games.is_empty())
            .map(|(i, _)| format!(r#"<li><a href="teams/{}.html"><span>{}</span></a></li>"#, TEAMS[*i].slug, esc(TEAMS[*i].label(lang))))
            .collect();
        if !links.is_empty() {
            let _ = write!(chips, r#"<h3>{}</h3><ul class="links">{links}</ul>"#, esc(t(lang, sport)));
        }
    }

    let (title, intro) = (t(lang, "match_title"), t(lang, "match_intro"));
    let mut body = format!("<h1>{}</h1>\n<p class=\"lead\">{}</p>\n{}\n{chips}", esc(title), esc(intro), trust_note(lang, "about.html"));
    body.push_str(&sections(lang, set, &list));
    body.push_str(&notes(lang));
    let rel = "match-trips.html";
    let mut out = vec![MatchPage { rel: rel.into(), html: page(lang, set, rel, title, intro, &body), listed: true }];

    for (i, games) in &teams {
        let x = &TEAMS[*i];
        let rel = format!("teams/{}.html", x.slug);
        let name = format!("{} ({})", x.label(lang), t(lang, x.sport));
        let title = t(lang, "team_title").replace("{t}", &name);
        let mut body = format!(
            "<p><a href=\"../match-trips.html\">← {}</a></p>\n<h1>{}</h1>\n<p class=\"lead\">{}</p>\n{}",
            esc(t(lang, "nav_matches")),
            esc(&title),
            esc(intro),
            trust_note(lang, "../about.html")
        );
        body.push_str(&sections(lang, set, games));
        body.push_str(&notes(lang));
        let mut html = page(lang, set, &rel, &title, intro, &body);
        if games.is_empty() {
            html = html.replacen("<head>", "<head>\n<meta name=\"robots\" content=\"noindex\">", 1);
        }
        out.push(MatchPage { rel, html, listed: !games.is_empty() });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, m, d).unwrap()
    }

    #[test]
    fn reads_followed_clubs_only() {
        let body = r#"[
          {"matchDateTimeUTC":"2027-01-27T20:00:00Z","team1":{"teamName":"Borussia Dortmund"},"team2":{"teamName":"AEK Athen"}},
          {"matchDateTimeUTC":"2027-01-27T20:00:00Z","team1":{"teamName":"Nowhere FC"},"team2":{"teamName":"FC Thun"}},
          {"matchDateTimeUTC":"2027-01-27T20:00:00Z","team1":{"teamName":"Paris St. Germain"},"team2":{"teamName":"FC Porto"}}]"#;
        let (list, unknown) = parse(body, "ucl", day(1, 1)).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!((list[0].date, list[0].destination()), (day(1, 27), Some("DUS")));
        assert_eq!(unknown.into_iter().collect::<Vec<_>>(), ["Nowhere FC"]);
    }

    #[test]
    fn a_trip_includes_the_nights_around_the_match() {
        let m = Match { date: day(2, 5), competition: "euroleague".into(), home: "Olimpia Milano".into(), away: "Panathinaikos".into(), airport: None };
        let fare = |a, b| Fare {
            id: String::new(), origin: "ATH".into(), destination: "MXP".into(), airline: String::new(),
            depart: a, return_date: b, price_eur: 90, typical_eur: 90, stops: 0, booking_url: None,
        };
        assert!(m.fits(&fare(day(2, 4), day(2, 6))));
        assert!(!m.fits(&fare(day(2, 5), day(2, 7)))); // lands on match day: too tight
        assert!(!m.fits(&fare(day(2, 3), day(2, 5)))); // leaves on match day
        assert!(m.origins().contains(&"ZRH"));
        // A home game in Athens is for fans abroad.
        let home = Match { home: "Panathinaikos".into(), away: "Real Madrid".into(), ..m.clone() };
        assert_eq!(home.origins(), ["ZRH", "GVA", "BSL"]);
        assert!(home.travelling().is_none());
        assert_eq!(m.travelling().map(|x| x.airport), Some("ATH"));
        // A derby is a home game, although the away club is followed too.
        assert!(Match { home: "Olympiacos".into(), ..m.clone() }.travelling().is_none());
    }

    #[test]
    fn tables_are_consistent() {
        let manual: MatchFile = serde_json::from_str(include_str!("../data/matches-manual.json")).unwrap();
        for m in &manual.matches {
            assert!(m.teams().next().is_some() && m.destination().is_some(), "{m:?}");
            assert!(CLUBS.iter().any(|c| c.0 == m.home) || team(m.sport(), &m.home).is_some(), "{m:?}");
            assert!(CLUBS.iter().any(|c| c.0 == m.away) || team(m.sport(), &m.away).is_some(), "{m:?}");
        }
        let slugs: BTreeSet<_> = TEAMS.iter().map(|x| x.slug).collect();
        assert_eq!(slugs.len(), TEAMS.len());
    }
}
