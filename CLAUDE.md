# air-offers.com

A static flight-deals site for Greece and Switzerland in five languages (el, de, fr, it, en),
built by a Rust CLI and deployed to GitHub Pages once a day. README.md covers usage and
deployment; this file covers what to know before changing things.

## Commands

```sh
cargo test                                # 15 tests; run before every push
cargo run --release -- fetch              # fares, travel warnings, price history -> data/
cargo run --release -- write [--max N] [--no-ai]   # new deal posts -> data/posts/
cargo run --release -- build              # static site -> dist/
cargo run --release -- all                # all three, as the daily workflow does
cd dist && python3 -m http.server 8766    # preview locally
```

`fetch` needs `TRAVELPAYOUTS_TOKEN` (env or the git-ignored `.travelpayouts-token`); without it,
sample fares are used and the site shows a "sample" banner. A full fetch takes a few minutes
(12 origins x 6 months of requests, plus the routes to upcoming matches). `write` uses Claude (`claude-opus-5-5`) when
`ANTHROPIC_API_KEY` is set, otherwise template posts.

## Layout

- `src/main.rs`: CLI, file loading and saving, the exclusion filter.
- `src/travelpayouts.rs`: the Aviasales prices API, city names, city-code mapping.
- `src/fares.rs`: `Fare`, `FareSet`, sample provider, deal picking.
- `src/history.rs`: daily median price per route (120 days); the "usual" price.
- `src/advisories.rs`: countries under a full German Foreign Office travel warning
  (Auswärtiges Amt open data), plus manual additions from `data/exclusions.json`.
- `src/places.rs`: built-in airports and regions, plus places registered from data at runtime.
- `src/writer.rs`: posts, by Claude or from templates.
- `src/site.rs`: page frame, home, posts, finder, sitemap, feeds.
- `src/routes.rs`: route pages (`flights/zrh-lis.html`) and airport pages (`from/zrh.html`).
- `src/about.rs`: the About page text in five languages.
- `src/holidays.rs`: public and school holidays for Greece and the 26 cantons, the notes on
  fare cards, the finder's holiday data and the `holidays-*.html` pages. `assets/finder.js`
  repeats the note logic in the browser; keep the two in step.
- `src/matches.rs`: match trips (`match-trips.html`, `teams/*.html`): European games of Greek and
  Swiss clubs with fares around them. Football and hockey come from OpenLigaDB into
  `data/matches.json`; basketball is `data/matches-manual.json`, kept by hand. Away games come
  first, with fares from the club's own airport: most fans live there and fly abroad.
- `src/i18n.rs`: `STRINGS` table, date and price formatting.
- `assets/`: `style.css`, `site.js`, `finder.js`, embedded into the binary with `include_str!`.
- `assets/sw.js`: service worker, written to the root with the asset version filled in. Pages and
  `data/` come from the network first; opened pages are kept for offline use and shown with the
  "saved copy" line. It must never touch other sites' requests (ads, booking). `assets/icons/`
  and `manifest()` in `site.rs` make the site installable.
- `data/`: committed by the daily bot (posts, history, advisories, places). `data/fares.json`
  is git-ignored and rebuilt each run.

## Rules

- **Every visible string exists in all five languages.** Add it to `STRINGS` in `i18n.rs`
  (order el, de, fr, it, en) or to the per-language arrays in `about.rs` and `writer.rs`.
  German is Swiss German: "ss", never "ß". Avoid putting city names after prepositions
  that change with gender or elision (Greek στη/στο, French à/de); use "A – B" instead.
- **The site only finds offers.** Copy must never suggest it sells tickets, takes bookings or
  payments, or gives customer service. No invented facts, reviews or testimonials; post
  templates state only what the fare data supports.
- **Destinations under a travel warning are never shown.** Anything that lists fares or posts
  must go through the exclusion (`excluded_countries`); keep the last saved list when the feed
  is down rather than showing everything.
- **Holiday dates come from official sources** (listed at the top of `holidays.rs`). Public
  holidays are calculated. Swiss school holidays are a table copied from the yearly EDK sheet
  and cover 2027 only: **add the 2028 sheet by mid-2027**. Holidays kept in only part of a
  canton get an asterisk and never count as a day off on a fare card.
- **Match data must stay free and allowed on a commercial site.** OpenLigaDB is ODbL 1.0: keep the
  credit on the match pages and the licence line in `data/matches.json`. Club names only, never
  logos, and never suggest we sell match tickets. The hand-kept EuroCup games
  end on 13 January 2027 and the EuroLeague ones in April: **add the play-offs, and new games each
  season, by hand**. When `fetch` warns about an unknown club, add it
  to `CLUBS` with the airport to fly to.
- **HTML is built with `format!` and raw strings `r#"..."#`.** A `"#` inside one ends it:
  write SVG colours as names or `rgb()` (`fill="white"`), not `fill="#fff"`. Escape all data
  with `esc()`.
- **Assets are versioned** (`?v=` fingerprint from `asset_version()`), so changes to
  `assets/` need no cache handling. New asset links must use `{v}` too.
- Booking links carry the Travelpayouts marker and `rel="nofollow sponsored noopener"`.
- The Travelpayouts Drive script (`TRAVELPAYOUTS_SCRIPT`) stays in the `<head>` of every page.
- Google AdSense (`ADSENSE_SCRIPT`, Auto ads) is in the `<head>` of every page, and `ads.txt`
  is written at the root. Ads must never imitate booking buttons or sit inside fare cards. The
  About page's privacy and "how the site is paid for" sections must stay accurate about both.

## Checking a change

Build, then screenshot with headless Chrome (light mode, desktop):

```sh
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --disable-gpu \
  --hide-scrollbars --blink-settings=preferredColorScheme=1 --window-size=1280,1400 \
  --virtual-time-budget=5000 --screenshot=out.png http://127.0.0.1:8766/en/index.html
```

Headless Chrome has a minimum window width, so check phone layouts by loading the page in a
390px-wide `<iframe>` rather than with `--window-size=390,...`.

## Deploying

Pushing to `main` deploys (`.github/workflows/daily.yml`, also daily at 05:15 UTC). The
workflow commits data back to `main` every day, so always `git pull --rebase` before pushing.
