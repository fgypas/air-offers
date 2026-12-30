//! Turns a deal into a post in all five languages: with Claude, or from a fixed template
//! when no Claude credentials are set up.

use chrono::{Datelike, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

use anthropic::error::RequestError;
use anthropic::{CallError, Client};
use anthropic::types::beta::messages::{
    BetaEffortLevel, BetaFallbacksParam, BetaMessageParam, BetaOutputConfig, MessageCreateParams,
};

use crate::fares::Fare;
use crate::i18n::{fmt_date, fmt_eur, fmt_range, stops_text, Lang};
use crate::places;

pub const MODEL: &str = "claude-opus-5-5";

/// A post in one language.
#[derive(Serialize, Deserialize, schemars::JsonSchema, Clone, Debug)]
pub struct PostText {
    /// Headline with the route and the price, at most about 70 characters.
    pub title: String,
    /// One sentence for the list of offers, at most about 160 characters.
    pub summary: String,
    /// Two or three short paragraphs of plain text.
    pub paragraphs: Vec<String>,
}

/// The same post in each site language, each written for its own readers.
#[derive(Serialize, Deserialize, schemars::JsonSchema, Clone, Debug)]
pub struct PostTexts {
    /// Greek, for readers in Greece.
    pub el: PostText,
    /// German, for readers in German-speaking Switzerland.
    pub de: PostText,
    /// French, for readers in French-speaking Switzerland.
    pub fr: PostText,
    /// Italian, for readers in Ticino and Italy.
    pub it: PostText,
    /// English, for international readers.
    pub en: PostText,
}

impl PostTexts {
    pub fn get(&self, lang: Lang) -> &PostText {
        match lang {
            Lang::El => &self.el,
            Lang::De => &self.de,
            Lang::Fr => &self.fr,
            Lang::It => &self.it,
            Lang::En => &self.en,
        }
    }

    fn all(&self) -> [&PostText; 5] {
        [&self.el, &self.de, &self.fr, &self.it, &self.en]
    }
}

/// What `write` saves in data/posts/.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Post {
    pub id: String,
    pub written_on: NaiveDate,
    /// The model id, or "template".
    pub written_by: String,
    /// A copy of the fare, so the post still reads right after the fares refresh.
    pub fare: Fare,
    pub texts: PostTexts,
    /// The fare's origin and destination, so the post can be shown on its own.
    #[serde(default)]
    pub places: Vec<crate::places::PlaceInfo>,
}

impl Post {
    pub fn by_ai(&self) -> bool {
        self.written_by != "template"
    }
}

pub fn post_id(fare: &Fare, today: NaiveDate) -> String {
    format!("{}-{}", today.format("%Y%m%d"), fare.id.to_lowercase())
}

const SYSTEM: &str = "\
You write short flight-deal posts for air-offers.com, a deals site for travellers in Greece and \
Switzerland. Each post appears in five languages. Write each one natively for its readers rather \
than translating word for word:
- el: Greek, for readers in Greece.
- de: German for German-speaking Switzerland. Use Swiss spelling: ss instead of ß.
- fr: French for French-speaking Switzerland.
- it: Italian for Ticino and Italy.
- en: English for international readers.

Use only the facts you are given: route, airline, dates, price, usual price, saving and stops. \
Give prices exactly as given, in euros, and dates as given. Do not invent fare conditions, \
baggage rules, seat counts, deadlines, events or claims about the airline. You may say a sentence \
about why the destination is worth visiting, using widely known, timeless facts about it. End \
with a short reminder that fares like this change quickly. Use the city names given for each \
language. Tone: friendly, clear and concise; no clickbait, no exclamation-mark chains, no emoji.

The title holds the route and the price, at most about 70 characters. The summary is one \
sentence of at most about 160 characters. The body is two or three short paragraphs of plain text \
without markdown.";

/// The facts Claude gets about one fare, with names and dates already in each language.
fn fare_facts(fare: &Fare) -> serde_json::Value {
    let (o, d) = (places::get(&fare.origin), places::get(&fare.destination));
    let per_lang = |f: &dyn Fn(Lang) -> String| -> serde_json::Value {
        Lang::ALL.iter().map(|&l| (l.code().to_string(), f(l).into())).collect::<serde_json::Map<_, _>>().into()
    };
    serde_json::json!({
        "origin_airport": fare.origin,
        "destination_airport": fare.destination,
        "origin_city": per_lang(&|l| o.name(l).to_string()),
        "destination_city": per_lang(&|l| d.name(l).to_string()),
        "airline": fare.airline,
        "trip": "round trip, economy",
        "outbound_date": per_lang(&|l| fmt_date(l, fare.depart)),
        "return_date": per_lang(&|l| fmt_date(l, fare.return_date)),
        "nights": fare.nights(),
        "price": per_lang(&|l| fmt_eur(l, fare.price_eur)),
        "usual_price": per_lang(&|l| fmt_eur(l, fare.typical_eur)),
        "saving_percent": fare.discount_pct(),
        "stops_each_way": per_lang(&|l| stops_text(l, fare.stops)),
    })
}

/// Why a post could not be written with Claude.
pub enum WriteError {
    /// No API key or `ant` sign-in was found.
    NoCredentials,
    Other(String),
}

pub struct ClaudeWriter {
    client: Client,
}

impl ClaudeWriter {
    /// Uses ANTHROPIC_API_KEY, or the sign-in from `ant auth login`.
    pub fn from_env() -> Result<Self, String> {
        Client::from_env()
            .map(|client| ClaudeWriter { client })
            .map_err(|e| e.to_string())
    }

    pub async fn write(&self, fare: &Fare) -> Result<PostTexts, WriteError> {
        let facts = serde_json::to_string_pretty(&fare_facts(fare))
            .map_err(|e| WriteError::Other(e.to_string()))?;
        let prompt = format!("Write the post for this deal.\n\n<deal>\n{facts}\n</deal>");
        let params = MessageCreateParams::new(MODEL, [BetaMessageParam::user(prompt)], 16000)
            .system(SYSTEM)
            .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium))
            // If a safety classifier declines, the API retries on a fallback model.
            .add_beta("server-side-fallback-2026-07-01")
            .fallbacks(BetaFallbacksParam::Default);
        let reply = self
            .client
            .beta()
            .messages()
            .parse::<PostTexts>(params)
            .await
            .map_err(|e| match e {
                CallError::Request(RequestError::MissingCredentials { .. }) => WriteError::NoCredentials,
                e => WriteError::Other(format!("Claude API call failed: {e}")),
            })?;
        let texts = reply
            .parsed_output
            .map_err(|e| WriteError::Other(format!("Claude returned no usable post: {e}")))?;
        validate(&texts).map_err(WriteError::Other)?;
        Ok(texts)
    }
}

fn validate(texts: &PostTexts) -> Result<(), String> {
    for (lang, text) in Lang::ALL.iter().zip(texts.all()) {
        if text.title.trim().is_empty()
            || text.summary.trim().is_empty()
            || text.paragraphs.iter().all(|p| p.trim().is_empty())
        {
            return Err(format!("the {} text is empty", lang.code()));
        }
    }
    Ok(())
}

/// A plain post from fixed sentences, for running without Claude.
const WEEKDAYS: [[&str; 7]; 5] = [
    ["Δευτέρα", "Τρίτη", "Τετάρτη", "Πέμπτη", "Παρασκευή", "Σάββατο", "Κυριακή"],
    ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"],
    ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"],
    ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"],
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
];

pub fn weekday(lang: Lang, d: NaiveDate) -> &'static str {
    WEEKDAYS[lang.index()][d.weekday().num_days_from_monday() as usize]
}

/// The season a date falls in (northern hemisphere): 0 winter, 1 spring, 2 summer, 3 autumn.
fn season(d: NaiveDate) -> usize {
    match d.month() {
        12 | 1 | 2 => 0,
        3..=5 => 1,
        6..=8 => 2,
        _ => 3,
    }
}

/// Posts written without Claude: plain facts in a friendly voice. Each post gets one of three
/// openings, chosen from its id, so the posts do not all read alike.
pub fn template_texts(fare: &Fare) -> PostTexts {
    let nights = (fare.return_date - fare.depart).num_days().max(0);
    let (dw, rw) = (fare.depart.weekday(), fare.return_date.weekday());
    let long_weekend = (2..=4).contains(&nights)
        && matches!(dw, Weekday::Thu | Weekday::Fri | Weekday::Sat)
        && matches!(rw, Weekday::Sun | Weekday::Mon | Weekday::Tue);
    let variant = fare.id.bytes().fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize)) % 3;
    let ssn = season(fare.depart);

    let make = |lang: Lang| {
        let (o, d) = (
            places::get(&fare.origin).name(lang),
            places::get(&fare.destination).name(lang),
        );
        let (p, typ) = (fmt_eur(lang, fare.price_eur), fmt_eur(lang, fare.typical_eur));
        let wd = |x: NaiveDate| WEEKDAYS[lang.index()][x.weekday().num_days_from_monday() as usize];
        let (dep, ret) = (fmt_date(lang, fare.depart), fmt_date(lang, fare.return_date));
        let (dwn, rwn) = (wd(fare.depart), wd(fare.return_date));
        let range = fmt_range(lang, fare.depart, fare.return_date);
        let (al, disc, n) = (&fare.airline, fare.discount_pct(), nights);
        match lang {
            Lang::El => {
                let nights_t = if n == 1 { "1 νύχτα".to_string() } else { format!("{n} νύχτες") };
                let art = |x: NaiveDate| if x.weekday() == Weekday::Sat { "το" } else { "την" };
                let season_t = ["χειμώνα", "άνοιξη", "καλοκαίρι", "φθινόπωρο"][ssn];
                let trip = if long_weekend { "Ένα μεγάλο Σαββατοκύριακο".to_string() } else { format!("Ταξίδι {nights_t}") };
                let title = [
                    format!("{o} – {d} με επιστροφή μόνο {p}"),
                    format!("{o} – {d}: {p} με επιστροφή, {disc}% κάτω από τη συνηθισμένη τιμή"),
                    format!("Φθηνές πτήσεις {o} – {d} από {p}"),
                ][variant].clone();
                let opening = [
                    format!("Βρήκαμε εισιτήριο με επιστροφή {o} – {d} με την {al} στα {p}. Συνήθως η διαδρομή κοστίζει γύρω στα {typ}, άρα είναι {disc}% φθηνότερα."),
                    format!("Αν σκεφτόσασταν ένα ταξίδι για {season_t}, αυτή η τιμή αξίζει μια ματιά: {o} – {d} και πίσω με {p}, ενώ συνήθως κοστίζει περίπου {typ}."),
                    format!("Η διαδρομή {o} – {d} κοστίζει συνήθως γύρω στα {typ}. Αυτή τη στιγμή η {al} έχει εισιτήριο με επιστροφή στα {p} – {disc}% λιγότερο."),
                ][variant].clone();
                let stops = match fare.stops { 0 => "Η πτήση είναι απευθείας.".to_string(), 1 => "Έχει μία ενδιάμεση στάση.".to_string(), k => format!("Έχει {k} ενδιάμεσες στάσεις.") };
                PostText {
                    title,
                    summary: format!("{trip} με την {al}, {range}: {p} αντί για τα συνηθισμένα {typ}."),
                    paragraphs: vec![
                        opening,
                        format!("Αναχώρηση {} {dwn} {dep} και επιστροφή {} {rwn} {ret} – {nights_t}. {stops}", art(fare.depart), art(fare.return_date)),
                        "Οι φθηνές θέσεις συνήθως εξαντλούνται γρήγορα και η τιμή μπορεί να αλλάξει ανά πάσα στιγμή. Πατήστε «Δείτε διαθεσιμότητα» για να δείτε την τρέχουσα τιμή στο Aviasales πριν αποφασίσετε.".to_string(),
                    ],
                }
            }
            Lang::De => {
                let nights_t = if n == 1 { "1 Nacht".to_string() } else { format!("{n} Nächte") };
                let season_t = ["Winter", "Frühling", "Sommer", "Herbst"][ssn];
                let trip = if long_weekend { "Ein verlängertes Wochenende".to_string() } else { format!("{nights_t} unterwegs") };
                let title = [
                    format!("{o} – {d} retour für nur {p}"),
                    format!("{o} – {d}: {p} retour, {disc} % unter dem üblichen Preis"),
                    format!("Günstig von {o} nach {d}: ab {p}"),
                ][variant].clone();
                let opening = [
                    format!("Wir haben einen Hin- und Rückflug von {o} nach {d} mit {al} für {p} gefunden. Normalerweise kostet die Strecke rund {typ} – das sind {disc} % weniger."),
                    format!("Falls Sie für den {season_t} eine Reise planen, lohnt sich ein Blick: {o} – {d} und zurück für {p}, sonst kostet die Strecke etwa {typ}."),
                    format!("Die Strecke {o} – {d} kostet meist um die {typ}. Gerade bietet {al} einen Hin- und Rückflug für {p} an – {disc} % günstiger."),
                ][variant].clone();
                let stops = match fare.stops { 0 => "Es ist ein Direktflug.".to_string(), 1 => "Unterwegs gibt es einen Zwischenstopp.".to_string(), k => format!("Unterwegs gibt es {k} Zwischenstopps.") };
                PostText {
                    title,
                    summary: format!("{trip} mit {al}, {range}: {p} statt der üblichen {typ}."),
                    paragraphs: vec![
                        opening,
                        format!("Hinflug am {dwn}, {dep}, Rückflug am {rwn}, {ret} – {nights_t}. {stops}"),
                        "Günstige Plätze sind meist schnell weg, und der Preis kann sich jederzeit ändern. Mit «Verfügbarkeit prüfen» sehen Sie den aktuellen Preis bei Aviasales, bevor Sie sich entscheiden.".to_string(),
                    ],
                }
            }
            Lang::Fr => {
                let nights_t = if n == 1 { "1 nuit".to_string() } else { format!("{n} nuits") };
                let season_t = ["cet hiver", "ce printemps", "cet été", "cet automne"][ssn];
                let trip = if long_weekend { "Un week-end prolongé".to_string() } else { format!("Un voyage de {nights_t}") };
                let title = [
                    format!("{o} – {d} aller-retour pour seulement {p}"),
                    format!("{o} – {d} : {p} aller-retour, {disc} % sous le prix habituel"),
                    format!("Vols pas chers {o} – {d} dès {p}"),
                ][variant].clone();
                let opening = [
                    format!("Nous avons trouvé un aller-retour {o} – {d} avec {al} à {p}. D’habitude, cette ligne coûte environ {typ} : c’est {disc} % de moins."),
                    format!("Si vous pensez partir {season_t}, ce prix mérite un coup d’œil : {o} – {d} aller-retour pour {p}, alors que la ligne coûte d’habitude environ {typ}."),
                    format!("La ligne {o} – {d} coûte généralement autour de {typ}. En ce moment, {al} propose un aller-retour à {p}, soit {disc} % de moins."),
                ][variant].clone();
                let stops = match fare.stops { 0 => "C’est un vol direct.".to_string(), 1 => "Il y a une escale.".to_string(), k => format!("Il y a {k} escales.") };
                PostText {
                    title,
                    summary: format!("{trip} avec {al}, {range} : {p} au lieu des {typ} habituels."),
                    paragraphs: vec![
                        opening,
                        format!("Départ le {dwn} {dep}, retour le {rwn} {ret} – {nights_t}. {stops}"),
                        "Les places à petit prix partent souvent vite, et le tarif peut changer à tout moment. Cliquez sur « Voir la disponibilité » pour connaître le prix actuel sur Aviasales avant de vous décider.".to_string(),
                    ],
                }
            }
            Lang::It => {
                let nights_t = if n == 1 { "1 notte".to_string() } else { format!("{n} notti") };
                let season_t = ["quest’inverno", "questa primavera", "quest’estate", "quest’autunno"][ssn];
                let trip = if long_weekend { "Un weekend lungo".to_string() } else { format!("Un viaggio di {nights_t}") };
                let title = [
                    format!("{o} – {d} andata e ritorno a soli {p}"),
                    format!("{o} – {d}: {p} andata e ritorno, il {disc}% sotto il solito prezzo"),
                    format!("Voli economici {o} – {d} da {p}"),
                ][variant].clone();
                let opening = [
                    format!("Abbiamo trovato un volo di andata e ritorno {o} – {d} con {al} a {p}. Di solito la tratta costa circa {typ}: il {disc}% in meno."),
                    format!("Se pensavi di partire {season_t}, questo prezzo merita un’occhiata: {o} – {d} andata e ritorno a {p}, mentre di solito la tratta costa circa {typ}."),
                    format!("La tratta {o} – {d} costa in genere intorno ai {typ}. In questo momento {al} offre un volo di andata e ritorno a {p}, il {disc}% in meno."),
                ][variant].clone();
                let stops = match fare.stops { 0 => "È un volo diretto.".to_string(), 1 => "C’è uno scalo.".to_string(), k => format!("Ci sono {k} scali.") };
                PostText {
                    title,
                    summary: format!("{trip} con {al}, {range}: {p} invece dei soliti {typ}."),
                    paragraphs: vec![
                        opening,
                        format!("Partenza {dwn} {dep}, ritorno {rwn} {ret} – {nights_t}. {stops}"),
                        "I posti economici di solito finiscono in fretta e il prezzo può cambiare in qualsiasi momento. Clicca su «Verifica disponibilità» per vedere il prezzo attuale su Aviasales prima di decidere.".to_string(),
                    ],
                }
            }
            Lang::En => {
                let nights_t = if n == 1 { "1 night".to_string() } else { format!("{n} nights") };
                let season_t = ["this winter", "this spring", "this summer", "this autumn"][ssn];
                let trip = if long_weekend { "A long weekend".to_string() } else { format!("{nights_t} away") };
                let title = [
                    format!("{o} to {d} and back for just {p}"),
                    format!("{o} – {d}: {p} return, {disc}% under the usual price"),
                    format!("Cheap flights from {o} to {d} from {p}"),
                ][variant].clone();
                let opening = [
                    format!("We found a round trip from {o} to {d} with {al} for {p}. This route usually costs around {typ}, so that's {disc}% less."),
                    format!("If you've been thinking about a trip {season_t}, this one is worth a look: {o} to {d} and back for {p}, when the route usually costs about {typ}."),
                    format!("Flights between {o} and {d} usually cost around {typ}. Right now {al} has a round trip for {p} – {disc}% less."),
                ][variant].clone();
                let stops = match fare.stops { 0 => "It's a direct flight.".to_string(), 1 => "There's one stop on the way.".to_string(), k => format!("There are {k} stops on the way.") };
                PostText {
                    title,
                    summary: format!("{trip} with {al}, {range}: {p} instead of the usual {typ}."),
                    paragraphs: vec![
                        opening,
                        format!("You'd fly out on {dwn} {dep} and come back on {rwn} {ret} – {nights_t}. {stops}"),
                        "Cheap seats like these tend to go quickly, and the price can change at any time. Click \"Check availability\" to see the current price on Aviasales before you decide.".to_string(),
                    ],
                }
            }
        }
    };
    PostTexts {
        el: make(Lang::El),
        de: make(Lang::De),
        fr: make(Lang::Fr),
        it: make(Lang::It),
        en: make(Lang::En),
    }
}
