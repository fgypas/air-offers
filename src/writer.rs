//! Turns a deal into a post in all five languages: with Claude, or from a fixed template
//! when no Claude credentials are set up.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use anthropic::error::RequestError;
use anthropic::{CallError, Client};
use anthropic::types::beta::messages::{
    BetaEffortLevel, BetaFallbacksParam, BetaMessageParam, BetaOutputConfig, MessageCreateParams,
};

use crate::fares::Fare;
use crate::i18n::{fmt_date, fmt_eur, stops_text, Lang};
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
pub fn template_texts(fare: &Fare) -> PostTexts {
    let make = |lang: Lang| {
        let (o, d) = (
            places::get(&fare.origin).name(lang),
            places::get(&fare.destination).name(lang),
        );
        let (p, typ) = (fmt_eur(lang, fare.price_eur), fmt_eur(lang, fare.typical_eur));
        let (dep, ret) = (fmt_date(lang, fare.depart), fmt_date(lang, fare.return_date));
        let (al, disc, stops) = (&fare.airline, fare.discount_pct(), stops_text(lang, fare.stops));
        let (title, summary, paragraphs) = match lang {
            Lang::El => (
                format!("{o} – {d} από {p} με επιστροφή"),
                format!("Με επιστροφή με {al}, {dep} – {ret}: {disc}% κάτω από τη συνήθη τιμή των {typ}."),
                [
                    format!("Εισιτήριο με επιστροφή από {o} προς {d} με {al} στα {p}, περίπου {disc}% φθηνότερα από τα συνήθη {typ}."),
                    format!("Αναχώρηση: {dep}. Επιστροφή: {ret}. {stops}."),
                    "Τέτοιες τιμές αλλάζουν γρήγορα, γι’ αυτό ελέγξτε σύντομα τη διαθεσιμότητα.".to_string(),
                ],
            ),
            Lang::De => (
                format!("{o} – {d} ab {p} hin und zurück"),
                format!("Hin- und Rückflug mit {al}, {dep} – {ret}: {disc} % unter dem üblichen Preis von {typ}."),
                [
                    format!("Mit {al} von {o} nach {d} und zurück für {p} – rund {disc} % günstiger als die üblichen {typ}."),
                    format!("Hinflug: {dep}. Rückflug: {ret}. {stops}."),
                    "Solche Preise ändern sich schnell – prüfen Sie die Verfügbarkeit bald.".to_string(),
                ],
            ),
            Lang::Fr => (
                format!("{o} – {d} dès {p} aller-retour"),
                format!("Aller-retour avec {al}, {dep} – {ret} : {disc} % sous le prix habituel de {typ}."),
                [
                    format!("Un aller-retour {o} – {d} avec {al} à {p}, environ {disc} % de moins que les {typ} habituels."),
                    format!("Aller : {dep}. Retour : {ret}. {stops}."),
                    "Ces tarifs changent vite : vérifiez rapidement la disponibilité.".to_string(),
                ],
            ),
            Lang::It => (
                format!("{o} – {d} da {p} andata e ritorno"),
                format!("Andata e ritorno con {al}, {dep} – {ret}: {disc}% in meno del solito prezzo di {typ}."),
                [
                    format!("Volo di andata e ritorno {o} – {d} con {al} a {p}, circa il {disc}% in meno dei soliti {typ}."),
                    format!("Andata: {dep}. Ritorno: {ret}. {stops}."),
                    "Tariffe come questa cambiano in fretta: verifica presto la disponibilità.".to_string(),
                ],
            ),
            Lang::En => (
                format!("{o} to {d} from {p} return"),
                format!("Round trip with {al}, {dep} – {ret}: {disc}% below the usual {typ}."),
                [
                    format!("{al} has a round trip from {o} to {d} for {p}, about {disc}% less than the usual {typ}."),
                    format!("Outbound: {dep}. Return: {ret}. {stops}."),
                    "Fares like this change quickly, so check availability soon.".to_string(),
                ],
            ),
        };
        PostText { title, summary, paragraphs: paragraphs.to_vec() }
    };
    PostTexts {
        el: make(Lang::El),
        de: make(Lang::De),
        fr: make(Lang::Fr),
        it: make(Lang::It),
        en: make(Lang::En),
    }
}
