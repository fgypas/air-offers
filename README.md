# air-offers.com

Flight deals from Greece and Switzerland to the world, and from the world to Greece and
Switzerland. The site is in Greek, German, French, Italian and English.

## Commands

```sh
cargo run -- fetch            # today's fares -> data/fares.json (sample data for now)
cargo run -- write [--max 6]  # posts about the best new deals -> data/posts/*.json
cargo run -- build            # static site -> dist/
cargo run -- all              # all three
```

Preview: `cd dist && python3 -m http.server 8765`, then open http://127.0.0.1:8765/.

## Claude

`write` asks Claude (`claude-opus-5-5`) to write each post natively in all five languages,
from the fare's facts only. It needs credentials: `ant auth login`, or set `ANTHROPIC_API_KEY`.
Without them, or with `--no-ai`, it writes plain template posts. Requests use server-side
refusal fallbacks (`fallbacks: "default"`), so a declined request is retried on another model.

## Layout

- `src/places.rs`: airports and cities, names in each language
- `src/fares.rs`: the `FareProvider` trait, the sample provider, and deal picking
- `src/writer.rs`: Claude and template post writers
- `src/site.rs`: HTML for the home page, post pages, the finder and the language chooser
- `src/i18n.rs`: interface text and date/price formatting
- `assets/`: CSS and the finder's script
- The build also writes `sitemap.xml`, `robots.txt`, `404.html`, `favicon.svg` and an RSS
  feed per language (`/el/feed.xml`, …). Absolute links use `SITE_URL`.

## Deployment (GitHub Pages, runs itself)

`.github/workflows/daily.yml` runs every day at 05:15 UTC, on every push to `main`, and
whenever you press **Run workflow** under Actions. It tests, fetches fares, writes posts,
builds the site, commits the new posts back to `data/posts/`, and deploys to GitHub Pages.

One-time setup:

1. Push this folder to a GitHub repository (public, for free GitHub Pages).
2. Settings → Pages → Source: **GitHub Actions**.
3. Optional, for Claude-written posts: Settings → Secrets and variables → Actions →
   New repository secret `ANTHROPIC_API_KEY` (a key from the Claude Console).
4. Optional, for air-offers.com:
   - Settings → Pages → Custom domain: `air-offers.com`, then tick Enforce HTTPS.
   - Settings → Secrets and variables → Actions → Variables: `SITE_URL` = `https://air-offers.com`.
   - At your DNS provider, for `air-offers.com` add A records `185.199.108.153`,
     `185.199.109.153`, `185.199.110.153`, `185.199.111.153`, and for `www` a CNAME to
     `<your-user>.github.io`.

## Next steps

- Real fares: add a `FareProvider` for Travelpayouts or Duffel in `src/fares.rs` and use it
  in `fetch()` in `src/main.rs`; set `booking_url` (affiliate links). The site drops the
  "sample data" banner when the provider's `is_sample()` is false.
