//! The About page: what the site does (it finds offers, nothing more), and what it does not.

use std::fmt::Write as _;

use crate::fares::FareSet;
use crate::i18n::Lang;
use crate::site::{esc, page};

struct About {
    title: &'static str,
    h1: &'static str,
    lead: &'static str,
    /// Headings and paragraphs; "{n}" is the number of fares checked.
    sections: [(&'static str, &'static str); 6],
}

const ABOUT: [About; 5] = [
    About {
        title: "Σχετικά με το air-offers.com",
        h1: "Βρίσκουμε προσφορές πτήσεων. Τίποτα περισσότερο.",
        lead: "Το air-offers.com είναι ένας μικρός, ανεξάρτητος ιστότοπος που ψάχνει φθηνές πτήσεις από και προς την Ελλάδα και την Ελβετία. Online από το 2010.",
        sections: [
            ("Τι κάνουμε", "Κάθε μέρα ελέγχουμε περίπου {n} πτήσεις με επιστροφή από Αθήνα, Θεσσαλονίκη, Ηράκλειο, Ζυρίχη, Γενεύη και Βασιλεία, καθώς και προς την Ελλάδα και την Ελβετία από άλλες μεγάλες πόλεις. Όταν μια τιμή είναι αισθητά χαμηλότερη από τη συνηθισμένη για τη διαδρομή, τη δείχνουμε εδώ. Αυτό είναι όλο."),
            ("Τι δεν κάνουμε", "Δεν πουλάμε εισιτήρια και δεν είμαστε ούτε ταξιδιωτικό γραφείο ούτε αεροπορική εταιρεία. Δεν δεχόμαστε κρατήσεις ή πληρωμές και δεν σας ζητάμε ποτέ προσωπικά στοιχεία ή στοιχεία πληρωμής. Την κράτηση, την πληρωμή, τις αλλαγές και την εξυπηρέτηση πελατών τις αναλαμβάνουν το Aviasales και η αεροπορική εταιρεία ή το πρακτορείο όπου κάνετε την κράτηση."),
            ("Από πού έρχονται οι τιμές", "Οι τιμές προέρχονται από το Aviasales, μια μηχανή αναζήτησης πτήσεων που συγκρίνει αεροπορικές εταιρείες και πρακτορεία. Αλλάζουν γρήγορα: μια προσφορά μπορεί να έχει ακριβύνει ή να μην υπάρχει πια όταν την ανοίξετε. Ελέγχετε πάντα την τελική τιμή πριν κάνετε κράτηση."),
            ("Πώς χρηματοδοτείται ο ιστότοπος", "Ο ιστότοπος είναι δωρεάν. Χρηματοδοτείται από διαφημίσεις της Google και από προμήθειες: αν κάνετε κράτηση αφού πατήσετε έναν από τους συνδέσμους μας, το Aviasales μπορεί να μας δώσει μια μικρή προμήθεια μέσω του δικτύου συνεργατών Travelpayouts. Εσείς δεν πληρώνετε τίποτα παραπάνω, και τίποτα από αυτά δεν επηρεάζει ποιες προσφορές δείχνουμε: επιλέγονται μόνο με βάση την τιμή."),
            ("Ταξιδιωτικές προειδοποιήσεις", "Δεν δείχνουμε προορισμούς για τους οποίους ισχύει επίσημη ταξιδιωτική προειδοποίηση του Ομοσπονδιακού Υπουργείου Εξωτερικών της Γερμανίας. Πριν ταξιδέψετε, ελέγξτε τις τρέχουσες ταξιδιωτικές οδηγίες του Υπουργείου Εξωτερικών της χώρας σας."),
            ("Προσωπικά δεδομένα", "Δεν έχουμε λογαριασμούς, φόρμες ή newsletter και δεν συλλέγουμε εμείς οι ίδιοι προσωπικά δεδομένα. Ο browser σας θυμάται τη γλώσσα που επιλέξατε και κρατά αντίγραφα των σελίδων που ανοίξατε, για να λειτουργούν χωρίς σύνδεση. Ο ιστότοπος φιλοξενείται στο GitHub Pages, που καταγράφει τεχνικά δεδομένα όπως διευθύνσεις IP για λόγους ασφαλείας. Δείχνει διαφημίσεις του Google AdSense: η Google χρησιμοποιεί cookies για να προβάλλει και να μετρά διαφημίσεις, και, αν το επιτρέψετε, για να τις εξατομικεύει· την επιλογή σας τη ρωτά το μήνυμα συγκατάθεσης της Google. Φορτώνει επίσης ένα script της Travelpayouts που μπορεί να ορίσει cookies ώστε να μας αποδίδονται οι κρατήσεις. Όταν κάνετε κράτηση, ισχύουν οι πολιτικές απορρήτου του Aviasales και της αεροπορικής εταιρείας."),
        ],
    },
    About {
        title: "Über air-offers.com",
        h1: "Wir finden Flugangebote. Mehr nicht.",
        lead: "air-offers.com ist eine kleine, unabhängige Website, die günstige Flüge von und nach Griechenland und der Schweiz sucht. Online seit 2010.",
        sections: [
            ("Was wir tun", "Jeden Tag prüfen wir rund {n} Hin- und Rückflüge ab Athen, Thessaloniki, Heraklion, Zürich, Genf und Basel sowie aus anderen grossen Städten nach Griechenland und in die Schweiz. Ist ein Preis deutlich tiefer als sonst auf dieser Strecke, zeigen wir ihn hier. Das ist alles."),
            ("Was wir nicht tun", "Wir verkaufen keine Tickets und sind weder Reisebüro noch Fluggesellschaft. Wir nehmen keine Buchungen oder Zahlungen entgegen und fragen nie nach Ihren persönlichen Daten oder Zahlungsdaten. Buchung, Zahlung, Änderungen und Kundenservice laufen über Aviasales und die Airline oder das Reisebüro, bei dem Sie buchen."),
            ("Woher die Preise kommen", "Die Preise stammen von Aviasales, einer Flugsuchmaschine, die Airlines und Reisebüros vergleicht. Sie ändern sich schnell: Ein Angebot kann teurer oder schon weg sein, wenn Sie es aufrufen. Prüfen Sie vor der Buchung immer den Endpreis."),
            ("Wie die Website finanziert wird", "Die Website ist kostenlos. Sie finanziert sich über Werbung von Google und über Provisionen: Wenn Sie nach einem Klick auf einen unserer Links buchen, erhalten wir von Aviasales über das Partnernetzwerk Travelpayouts möglicherweise eine kleine Provision. Für Sie kostet das nichts extra, und beides beeinflusst nicht, welche Angebote wir zeigen: Sie werden allein nach dem Preis ausgewählt."),
            ("Reisewarnungen", "Ziele mit einer offiziellen Reisewarnung des deutschen Auswärtigen Amts zeigen wir nicht. Informieren Sie sich vor der Reise über die aktuellen Reisehinweise des EDA oder Ihres eigenen Landes."),
            ("Datenschutz", "Es gibt bei uns keine Konten, Formulare oder Newsletter, und wir selbst sammeln keine Personendaten. Ihr Browser merkt sich die gewählte Sprache und speichert Kopien der geöffneten Seiten, damit sie offline funktionieren. Die Website wird über GitHub Pages bereitgestellt, das aus Sicherheitsgründen technische Daten wie IP-Adressen protokolliert. Sie zeigt Werbung von Google AdSense: Google verwendet Cookies, um Anzeigen auszuliefern und zu messen und, wenn Sie zustimmen, zu personalisieren; danach fragt Sie das Einwilligungsfenster von Google. Ausserdem lädt die Website ein Skript von Travelpayouts, das Cookies setzen kann, um uns Buchungen zuzuordnen. Bei der Buchung gelten die Datenschutzbestimmungen von Aviasales und der Airline."),
        ],
    },
    About {
        title: "À propos d’air-offers.com",
        h1: "Nous trouvons des offres de vols. Rien de plus.",
        lead: "air-offers.com est un petit site indépendant qui cherche des vols pas chers au départ et à destination de la Grèce et de la Suisse. En ligne depuis 2010.",
        sections: [
            ("Ce que nous faisons", "Chaque jour, nous vérifions environ {n} allers-retours au départ d’Athènes, de Thessalonique, d’Héraklion, de Zurich, de Genève et de Bâle, ainsi que vers la Grèce et la Suisse depuis d’autres grandes villes. Quand un tarif est nettement plus bas que d’habitude sur une ligne, nous l’affichons ici. C’est tout."),
            ("Ce que nous ne faisons pas", "Nous ne vendons pas de billets et nous ne sommes ni une agence de voyages ni une compagnie aérienne. Nous ne prenons ni réservations ni paiements, et nous ne vous demandons jamais vos données personnelles ou de paiement. La réservation, le paiement, les modifications et le service client sont assurés par Aviasales et par la compagnie ou l’agence auprès de laquelle vous réservez."),
            ("D’où viennent les prix", "Les prix proviennent d’Aviasales, un moteur de recherche de vols qui compare compagnies et agences. Ils changent vite : un tarif peut avoir augmenté ou disparu au moment où vous le consultez. Vérifiez toujours le prix final avant de réserver."),
            ("Comment le site est financé", "Le site est gratuit. Il est financé par des publicités de Google et par des commissions : si vous réservez après avoir cliqué sur l’un de nos liens, Aviasales peut nous verser une petite commission via le réseau d’affiliation Travelpayouts. Cela ne vous coûte rien de plus et n’influence pas les offres affichées : elles sont choisies uniquement selon le prix."),
            ("Avertissements aux voyageurs", "Nous n’affichons pas les destinations faisant l’objet d’un avertissement officiel du ministère fédéral allemand des Affaires étrangères. Avant de partir, consultez les conseils aux voyageurs actuels du DFAE ou de votre pays."),
            ("Protection des données", "Pas de compte, de formulaire ni de newsletter chez nous, et nous ne collectons pas nous-mêmes de données personnelles. Votre navigateur mémorise la langue choisie et garde une copie des pages ouvertes pour qu’elles fonctionnent hors ligne. Le site est hébergé sur GitHub Pages, qui enregistre des données techniques comme les adresses IP pour des raisons de sécurité. Il affiche des publicités Google AdSense : Google utilise des cookies pour diffuser et mesurer les annonces et, si vous l’acceptez, pour les personnaliser ; le message de consentement de Google vous demande votre choix. Le site charge aussi un script de Travelpayouts qui peut déposer des cookies pour nous attribuer les réservations. Lors de la réservation, ce sont les politiques de confidentialité d’Aviasales et de la compagnie qui s’appliquent."),
        ],
    },
    About {
        title: "Chi siamo – air-offers.com",
        h1: "Troviamo offerte di voli. Niente di più.",
        lead: "air-offers.com è un piccolo sito indipendente che cerca voli economici da e per la Grecia e la Svizzera. Online dal 2010.",
        sections: [
            ("Cosa facciamo", "Ogni giorno controlliamo circa {n} voli di andata e ritorno da Atene, Salonicco, Heraklion, Zurigo, Ginevra e Basilea, e verso la Grecia e la Svizzera da altre grandi città. Quando una tariffa è nettamente più bassa del solito su una tratta, la mostriamo qui. Tutto qui."),
            ("Cosa non facciamo", "Non vendiamo biglietti e non siamo né un’agenzia di viaggi né una compagnia aerea. Non accettiamo prenotazioni né pagamenti e non ti chiediamo mai dati personali o di pagamento. Prenotazione, pagamento, modifiche e assistenza clienti sono gestiti da Aviasales e dalla compagnia aerea o dall’agenzia con cui prenoti."),
            ("Da dove vengono i prezzi", "I prezzi provengono da Aviasales, un motore di ricerca voli che confronta compagnie aeree e agenzie. Cambiano in fretta: un’offerta può costare di più o non essere più disponibile quando la apri. Controlla sempre il prezzo finale prima di prenotare."),
            ("Come si finanzia il sito", "Il sito è gratuito. Si finanzia con la pubblicità di Google e con le commissioni: se prenoti dopo aver cliccato su uno dei nostri link, Aviasales può riconoscerci una piccola commissione tramite la rete di affiliazione Travelpayouts. Per te non c’è alcun costo in più e nulla di questo cambia le offerte che mostriamo: sono scelte solo in base al prezzo."),
            ("Avvisi di viaggio", "Non mostriamo destinazioni con un avviso ufficiale di sconsiglio di viaggio del Ministero federale degli Esteri tedesco. Prima di partire, consulta i consigli di viaggio aggiornati del DFAE o del tuo Paese."),
            ("Privacy", "Non abbiamo account, moduli o newsletter e non raccogliamo direttamente dati personali. Il tuo browser ricorda la lingua scelta e conserva una copia delle pagine aperte, così funzionano anche offline. Il sito è ospitato su GitHub Pages, che registra dati tecnici come gli indirizzi IP per motivi di sicurezza. Mostra annunci di Google AdSense: Google usa cookie per pubblicare e misurare gli annunci e, se acconsenti, per personalizzarli; la tua scelta ti viene chiesta dal messaggio di consenso di Google. Il sito carica anche uno script di Travelpayouts che può impostare cookie per attribuirci le prenotazioni. Quando prenoti, valgono le informative sulla privacy di Aviasales e della compagnia aerea."),
        ],
    },
    About {
        title: "About air-offers.com",
        h1: "We find flight offers. Nothing more.",
        lead: "air-offers.com is a small, independent site that looks for cheap flights to and from Greece and Switzerland. Online since 2010.",
        sections: [
            ("What we do", "Every day we check around {n} round-trip fares from Athens, Thessaloniki, Heraklion, Zurich, Geneva and Basel, and to Greece and Switzerland from other major cities. When a fare is clearly cheaper than the route usually costs, we show it here. That's all we do."),
            ("What we don't do", "We don't sell tickets, and we aren't a travel agency or an airline. We don't take bookings or payments, and we never ask for your personal or payment details. Booking, payment, changes and customer service are handled by Aviasales and the airline or agency you book with."),
            ("Where the prices come from", "Prices come from Aviasales, a flight search engine that compares airlines and travel agencies. They change quickly, so a fare may cost more or be gone by the time you look. Always check the final price before you book."),
            ("How the site is paid for", "The site is free. It's paid for by ads from Google and by commissions: if you book after clicking one of our links, Aviasales may pay us a small commission through the Travelpayouts affiliate network. You don't pay anything extra, and neither changes which offers we show: they're chosen by price alone."),
            ("Travel warnings", "We don't show destinations under an official travel warning from the German Federal Foreign Office. Before you travel, check the current advice from the Swiss FDFA or your own government."),
            ("Privacy", "We have no accounts, forms or newsletters, and we don't collect personal data ourselves. Your browser remembers the language you chose and keeps copies of the pages you've opened so they work offline. The site is hosted on GitHub Pages, which logs technical data such as IP addresses for security. It shows ads from Google AdSense: Google uses cookies to serve and measure ads and, if you agree, to personalise them; Google's consent message asks for your choice. The site also loads a script from Travelpayouts that may set cookies so bookings are credited to us. When you book, the privacy policies of Aviasales and the airline apply."),
        ],
    },
];

pub fn about_page(lang: Lang, fares: &FareSet) -> String {
    let a = &ABOUT[lang.index()];
    // Rounded down to the hundred, as the text says "around".
    let n = (fares.fares.len() / 100 * 100).max(100).to_string();
    let mut body = format!(
        r#"<article class="post-page about">
<h1>{}</h1>
<p class="lead">{}</p>
"#,
        esc(a.h1),
        esc(a.lead)
    );
    for (i, (h, p)) in a.sections.iter().enumerate() {
        let class = if i == 1 { r#" class="highlight""# } else { "" };
        let _ = write!(body, "<section{class}><h2>{}</h2><p>{}</p></section>\n", esc(h), esc(&p.replace("{n}", &n)));
    }
    body.push_str("</article>");
    page(lang, fares, "about.html", a.title, a.lead, &body)
}
