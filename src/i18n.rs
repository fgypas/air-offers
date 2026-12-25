//! The five site languages and the interface text in each.

use chrono::{Datelike, NaiveDate};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    El,
    De,
    Fr,
    It,
    En,
}

impl Lang {
    pub const ALL: [Lang; 5] = [Lang::El, Lang::De, Lang::Fr, Lang::It, Lang::En];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn code(self) -> &'static str {
        ["el", "de", "fr", "it", "en"][self.index()]
    }

    /// The language's name in itself, for the language switcher.
    pub fn native_name(self) -> &'static str {
        ["Ελληνικά", "Deutsch", "Français", "Italiano", "English"][self.index()]
    }

    /// For Open Graph: Greek for Greece, the others for Switzerland, English international.
    pub fn locale(self) -> &'static str {
        ["el_GR", "de_CH", "fr_CH", "it_CH", "en_GB"][self.index()]
    }

    /// The finder's preselected home airport.
    pub fn default_origin(self) -> &'static str {
        ["ATH", "ZRH", "GVA", "ZRH", ""][self.index()]
    }
}

/// Interface strings, in the order of `Lang::ALL`: el, de, fr, it, en.
const STRINGS: &[(&str, [&str; 5])] = &[
    ("tagline", [
        "Αεροπορικές προσφορές από Ελλάδα και Ελβετία για όλο τον κόσμο – και αντίστροφα",
        "Flugangebote aus Griechenland und der Schweiz in die ganze Welt – und zurück",
        "Bons plans vols depuis la Grèce et la Suisse vers le monde entier – et retour",
        "Offerte voli da Grecia e Svizzera verso tutto il mondo – e ritorno",
        "Flight deals from Greece and Switzerland to the world – and back",
    ]),
    ("nav_offers", ["Προσφορές", "Angebote", "Offres", "Offerte", "Offers"]),
    ("nav_about", ["Σχετικά", "Über uns", "À propos", "Chi siamo", "About"]),
    ("trust_only", [
        "Εμείς απλώς βρίσκουμε προσφορές. Την κράτηση την κάνετε απευθείας στο Aviasales ή στην αεροπορική εταιρεία.",
        "Wir finden nur Angebote. Sie buchen direkt bei Aviasales oder der Airline.",
        "Nous trouvons seulement des offres. Vous réservez directement auprès d’Aviasales ou de la compagnie.",
        "Noi troviamo solo le offerte. Prenoti direttamente su Aviasales o con la compagnia aerea.",
        "We only find offers. You book directly with Aviasales or the airline.",
    ]),
    ("trust_pay", ["Δεν σας ζητάμε ποτέ στοιχεία πληρωμής.", "Wir fragen nie nach Ihren Zahlungsdaten.", "Nous ne demandons jamais vos données de paiement.", "Non ti chiediamo mai i dati di pagamento.", "We never ask for your payment details."]),
    ("trust_free", ["Δωρεάν · online από το 2010", "Kostenlos · online seit 2010", "Gratuit · en ligne depuis 2010", "Gratis · online dal 2010", "Free · online since 2010"]),
    ("how_it_works", ["Πώς λειτουργεί", "So funktioniert’s", "Comment ça marche", "Come funziona", "How it works"]),
    ("book_note", [
        "Η κράτηση γίνεται στο Aviasales. Το air-offers.com απλώς βρίσκει προσφορές.",
        "Gebucht wird bei Aviasales. air-offers.com findet nur die Angebote.",
        "La réservation se fait sur Aviasales. air-offers.com trouve seulement les offres.",
        "La prenotazione avviene su Aviasales. air-offers.com trova solo le offerte.",
        "You book on Aviasales. air-offers.com only finds the offers.",
    ]),
    ("nav_finder", ["Αναζήτηση προσφορών", "Angebotsfinder", "Chercheur de bons plans", "Cerca offerte", "Deal finder"]),
    ("latest", ["Τελευταίες προσφορές", "Neueste Angebote", "Dernières offres", "Ultime offerte", "Latest offers"]),
    ("sample_banner", [
        "Προεπισκόπηση με δοκιμαστικά δεδομένα: οι τιμές είναι επινοημένες για δοκιμή και δεν μπορούν να κρατηθούν.",
        "Vorschau mit Beispieldaten: Diese Preise sind zu Testzwecken erfunden und nicht buchbar.",
        "Aperçu avec des données d’exemple : ces prix sont fictifs, à des fins de test, et ne sont pas réservables.",
        "Anteprima con dati di esempio: questi prezzi sono inventati per i test e non sono prenotabili.",
        "Preview with sample data: these prices are made up for testing and cannot be booked.",
    ]),
    ("from", ["Από", "Ab", "Départ", "Da", "From"]),
    ("to", ["Προς", "Nach", "Destination", "A", "To"]),
    ("any_airport", ["Οποιοδήποτε αεροδρόμιο", "Beliebiger Flughafen", "Tous les aéroports", "Qualsiasi aeroporto", "Any airport"]),
    ("anywhere", ["Οπουδήποτε", "Überallhin", "N’importe où", "Ovunque", "Anywhere"]),
    ("max_price", ["Μέγιστη τιμή (€)", "Höchstpreis (€)", "Prix max. (€)", "Prezzo massimo (€)", "Max price (€)"]),
    ("month", ["Μήνας", "Monat", "Mois", "Mese", "Month"]),
    ("any_month", ["Οποιοσδήποτε μήνας", "Beliebiger Monat", "Tous les mois", "Qualsiasi mese", "Any month"]),
    ("direct_only", ["Μόνο απευθείας πτήσεις", "Nur Direktflüge", "Vols directs uniquement", "Solo voli diretti", "Direct flights only"]),
    ("sort", ["Ταξινόμηση", "Sortieren", "Trier", "Ordina", "Sort"]),
    ("sort_price", ["Χαμηλότερη τιμή", "Niedrigster Preis", "Prix le plus bas", "Prezzo più basso", "Lowest price"]),
    ("sort_discount", ["Μεγαλύτερη έκπτωση", "Grösste Ersparnis", "Plus grosse économie", "Maggior risparmio", "Biggest saving"]),
    ("sort_date", ["Πλησιέστερη ημερομηνία", "Frühestes Datum", "Le plus tôt", "Data più vicina", "Soonest"]),
    ("results", ["{n} προσφορές", "{n} Angebote", "{n} offres", "{n} offerte", "{n} offers"]),
    ("no_results", [
        "Δεν βρέθηκαν προσφορές. Δοκιμάστε υψηλότερη τιμή ή άλλο μήνα.",
        "Keine passenden Angebote. Versuchen Sie einen höheren Preis oder einen anderen Monat.",
        "Aucune offre ne correspond. Essayez un prix plus élevé ou un autre mois.",
        "Nessuna offerta trovata. Prova un prezzo più alto o un altro mese.",
        "No offers match. Try a higher price or another month.",
    ]),
    ("direct", ["Απευθείας", "Direkt", "Direct", "Diretto", "Direct"]),
    ("stop_one", ["1 στάση", "1 Stopp", "1 escale", "1 scalo", "1 stop"]),
    ("stops_many", ["{n} στάσεις", "{n} Stopps", "{n} escales", "{n} scali", "{n} stops"]),
    ("round_trip", ["Με επιστροφή", "Hin und zurück", "Aller-retour", "Andata e ritorno", "Round trip"]),
    ("usually", ["συνήθως {p}", "sonst {p}", "habituellement {p}", "di solito {p}", "usually {p}"]),
    ("read_more", ["Περισσότερα", "Weiterlesen", "Lire la suite", "Leggi di più", "Read more"]),
    ("all_offers", ["Όλες οι προσφορές", "Alle Angebote", "Toutes les offres", "Tutte le offerte", "All offers"]),
    ("not_bookable", [
        "Δοκιμαστική τιμή – δεν κρατείται",
        "Beispielpreis – nicht buchbar",
        "Tarif fictif – non réservable",
        "Tariffa di esempio – non prenotabile",
        "Sample fare – not bookable",
    ]),
    ("book", ["Δείτε διαθεσιμότητα", "Verfügbarkeit prüfen", "Voir la disponibilité", "Verifica disponibilità", "Check availability"]),
    ("written_ai", [
        "Το κείμενο γράφτηκε με τη βοήθεια τεχνητής νοημοσύνης.",
        "Dieser Text wurde mit KI verfasst.",
        "Ce texte a été rédigé avec l’aide de l’IA.",
        "Questo testo è stato scritto con l’aiuto dell’IA.",
        "This text was written with AI.",
    ]),
    ("no_posts", [
        "Δεν υπάρχουν ακόμη προσφορές.",
        "Noch keine Angebote.",
        "Aucune offre pour l’instant.",
        "Ancora nessuna offerta.",
        "No offers posted yet.",
    ]),
    ("finder_intro", [
        "Διαλέξτε αεροδρόμιο και προϋπολογισμό – θα σας δείξουμε τις φθηνότερες τιμές που βρήκαμε.",
        "Wählen Sie Ihren Flughafen und Ihr Budget – wir zeigen die günstigsten Preise, die wir gefunden haben.",
        "Choisissez votre aéroport et votre budget : nous vous montrons les tarifs les moins chers que nous avons trouvés.",
        "Scegli il tuo aeroporto e il budget: ti mostriamo le tariffe più economiche che abbiamo trovato.",
        "Pick your airport and budget – we’ll show the cheapest fares we’ve found.",
    ]),
    ("find_more", [
        "Βρείτε περισσότερες προσφορές",
        "Weitere Angebote finden",
        "Trouver d’autres offres",
        "Trova altre offerte",
        "Find more deals",
    ]),
    ("footer", [
        "Οι τιμές αλλάζουν γρήγορα και δεν είναι εγγυημένες.",
        "Preise ändern sich schnell und sind nicht garantiert.",
        "Les prix changent vite et ne sont pas garantis.",
        "I prezzi cambiano rapidamente e non sono garantiti.",
        "Prices change quickly and are not guaranteed.",
    ]),
    ("updated", ["Ενημέρωση: {d}", "Aktualisiert am {d}", "Mis à jour le {d}", "Aggiornato il {d}", "Updated {d}"]),
    ("depart", ["Αναχώρηση", "Hinflug", "Aller", "Andata", "Outbound"]),
    ("return", ["Επιστροφή", "Rückflug", "Retour", "Ritorno", "Return"]),
    ("airline", ["Αεροπορική", "Airline", "Compagnie", "Compagnia", "Airline"]),
    ("grp_gr", ["Ελλάδα", "Griechenland", "Grèce", "Grecia", "Greece"]),
    ("grp_ch", ["Ελβετία", "Schweiz", "Suisse", "Svizzera", "Switzerland"]),
    ("grp_world", ["Κόσμος", "Welt", "Monde", "Mondo", "World"]),
    ("grp_europe", ["Ευρώπη", "Europa", "Europe", "Europa", "Europe"]),
    ("grp_mideast", ["Μέση Ανατολή", "Naher Osten", "Moyen-Orient", "Medio Oriente", "Middle East"]),
    ("grp_africa", ["Αφρική", "Afrika", "Afrique", "Africa", "Africa"]),
    ("grp_asia", ["Ασία", "Asien", "Asie", "Asia", "Asia"]),
    ("grp_americas", ["Αμερική", "Amerika", "Amériques", "Americhe", "Americas"]),
    ("grp_oceania", ["Ωκεανία", "Ozeanien", "Océanie", "Oceania", "Oceania"]),
    ("excluded_note", [
        "Δεν εμφανίζονται προορισμοί για τους οποίους ισχύει επίσημη ταξιδιωτική προειδοποίηση (Reisewarnung) του Ομοσπονδιακού Υπουργείου Εξωτερικών της Γερμανίας.",
        "Ziele mit einer offiziellen Reisewarnung des deutschen Auswärtigen Amts werden nicht angezeigt.",
        "Les destinations faisant l’objet d’un avertissement officiel aux voyageurs (Reisewarnung) du ministère fédéral allemand des Affaires étrangères ne sont pas affichées.",
        "Le destinazioni con un avviso ufficiale di sconsiglio di viaggio (Reisewarnung) del Ministero federale degli Esteri tedesco non sono mostrate.",
        "Destinations under an official travel warning (Reisewarnung) from the German Federal Foreign Office are not shown.",
    ]),
    ("route_title", ["{o} → {d}: πτήσεις από {p}", "{o} → {d}: Flüge ab {p}", "{o} → {d} : vols dès {p}", "{o} → {d}: voli da {p}", "{o} → {d}: flights from {p}"]),
    ("route_title_none", ["Πτήσεις {o} → {d}", "Flüge {o} → {d}", "Vols {o} → {d}", "Voli {o} → {d}", "Flights {o} → {d}"]),
    ("route_intro", [
        "Οι φθηνότερες πτήσεις με επιστροφή που βρήκαμε στη διαδρομή {o} – {d} για τους επόμενους μήνες. Οι τιμές αλλάζουν γρήγορα, γι’ αυτό ελέγξτε τη διαθεσιμότητα.",
        "Die günstigsten Hin- und Rückflüge, die wir auf der Strecke {o} – {d} für die nächsten Monate gefunden haben. Preise ändern sich schnell – prüfen Sie die Verfügbarkeit.",
        "Les allers-retours les moins chers que nous avons trouvés sur la ligne {o} – {d} pour les prochains mois. Les prix changent vite : vérifiez la disponibilité.",
        "I voli di andata e ritorno più economici che abbiamo trovato sulla tratta {o} – {d} per i prossimi mesi. I prezzi cambiano in fretta: verifica la disponibilità.",
        "The cheapest round trips we found on the {o} – {d} route for the coming months. Prices change quickly, so check availability.",
    ]),
    ("route_none", [
        "Αυτή τη στιγμή δεν έχουμε προσφορές σε αυτή τη διαδρομή. Ξαναδείτε σύντομα ή δείτε άλλες διαδρομές παρακάτω.",
        "Zurzeit haben wir keine Angebote auf dieser Strecke. Schauen Sie bald wieder vorbei oder sehen Sie sich die anderen Strecken unten an.",
        "Nous n’avons pas d’offre en ce moment sur cette ligne. Revenez bientôt ou consultez les autres lignes ci-dessous.",
        "Al momento non abbiamo offerte su questa tratta. Torna presto o guarda le altre tratte qui sotto.",
        "We have no offers on this route right now. Check back soon, or see other routes below.",
    ]),
    ("more_from", ["{o}: άλλοι προορισμοί", "{o}: weitere Ziele", "{o} : autres destinations", "{o}: altre destinazioni", "{o}: other destinations"]),
    ("more_to", ["{d}: από άλλα αεροδρόμια", "{d}: ab anderen Flughäfen", "{d} : depuis d’autres aéroports", "{d}: da altri aeroporti", "{d}: from other airports"]),
    ("hub_title", ["{o}: φθηνές πτήσεις", "Günstige Flüge ab {o}", "{o} : vols pas chers", "Voli economici da {o}", "Cheap flights from {o}"]),
    ("hub_intro", [
        "Όλοι οι προορισμοί που βρήκαμε, με τη φθηνότερη πτήση με επιστροφή πρώτα.",
        "Alle Ziele, die wir gefunden haben – der günstigste Hin- und Rückflug zuerst.",
        "Toutes les destinations trouvées, de l’aller-retour le moins cher au plus cher.",
        "Tutte le destinazioni che abbiamo trovato, a partire dal volo di andata e ritorno più economico.",
        "Every destination we found, cheapest round trip first.",
    ]),
    ("all_destinations", ["Όλοι οι προορισμοί", "Alle Ziele", "Toutes les destinations", "Tutte le destinazioni", "All destinations"]),
    ("from_airport", ["Φθηνές πτήσεις από το αεροδρόμιό σας", "Günstige Flüge ab Ihrem Flughafen", "Vols pas chers depuis votre aéroport", "Voli economici dal tuo aeroporto", "Cheap flights from your airport"]),
    ("from_price", ["από {p}", "ab {p}", "dès {p}", "da {p}", "from {p}"]),
    ("more_dates", ["Περισσότερες ημερομηνίες σε αυτή τη διαδρομή", "Weitere Daten auf dieser Strecke", "Autres dates sur cette ligne", "Altre date su questa tratta", "More dates on this route"]),
    ("route_offers", ["Όλες οι προσφορές της διαδρομής", "Alle Angebote auf dieser Strecke", "Toutes les offres sur cette ligne", "Tutte le offerte su questa tratta", "All offers on this route"]),
    ("loading", ["Φόρτωση…", "Wird geladen…", "Chargement…", "Caricamento…", "Loading…"]),
    ("choose_lang", ["Επιλέξτε γλώσσα", "Sprache wählen", "Choisissez votre langue", "Scegli la lingua", "Choose your language"]),
];

pub fn t(lang: Lang, key: &str) -> &'static str {
    STRINGS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v[lang.index()])
        .unwrap_or_else(|| panic!("missing string {key}"))
}

/// All interface strings for one language, for the finder's script.
pub fn all_strings(lang: Lang) -> serde_json::Map<String, serde_json::Value> {
    STRINGS
        .iter()
        .map(|(k, v)| (k.to_string(), v[lang.index()].into()))
        .collect()
}

const MONTHS: [[&str; 12]; 5] = [
    // Greek dates use the genitive: 12 Μαρτίου.
    ["Ιανουαρίου", "Φεβρουαρίου", "Μαρτίου", "Απριλίου", "Μαΐου", "Ιουνίου", "Ιουλίου", "Αυγούστου", "Σεπτεμβρίου", "Οκτωβρίου", "Νοεμβρίου", "Δεκεμβρίου"],
    ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
    ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
    ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"],
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
];

pub fn fmt_date(lang: Lang, d: NaiveDate) -> String {
    let month = MONTHS[lang.index()][d.month0() as usize];
    match lang {
        Lang::De => format!("{}. {} {}", d.day(), month, d.year()),
        _ => format!("{} {} {}", d.day(), month, d.year()),
    }
}

const SHORT_MONTHS: [[&str; 12]; 5] = [
    ["Ιαν", "Φεβ", "Μαρ", "Απρ", "Μαΐ", "Ιουν", "Ιουλ", "Αυγ", "Σεπ", "Οκτ", "Νοε", "Δεκ"],
    ["Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sept.", "Okt.", "Nov.", "Dez."],
    ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."],
    ["gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic"],
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
];

/// A short date range: "14 – 17 Feb 2027", "28 Jan – 3 Feb 2027".
pub fn fmt_range(lang: Lang, a: NaiveDate, b: NaiveDate) -> String {
    let m = |d: NaiveDate| SHORT_MONTHS[lang.index()][d.month0() as usize];
    let day = |d: NaiveDate| match lang {
        Lang::De => format!("{}.", d.day()),
        _ => d.day().to_string(),
    };
    if a.year() != b.year() {
        format!("{} {} {} – {} {} {}", day(a), m(a), a.year(), day(b), m(b), b.year())
    } else if a.month() != b.month() {
        format!("{} {} – {} {} {}", day(a), m(a), day(b), m(b), b.year())
    } else {
        format!("{} – {} {} {}", day(a), day(b), m(b), b.year())
    }
}

pub fn fmt_eur(lang: Lang, amount: u32) -> String {
    match lang {
        Lang::En => format!("€{amount}"),
        _ => format!("{amount}\u{a0}€"),
    }
}

pub fn stops_text(lang: Lang, stops: u8) -> String {
    match stops {
        0 => t(lang, "direct").to_string(),
        1 => t(lang, "stop_one").to_string(),
        n => t(lang, "stops_many").replace("{n}", &n.to_string()),
    }
}
