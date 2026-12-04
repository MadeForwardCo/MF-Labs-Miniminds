# MF Labs – Miniminds

The MF Labs Console, built as a single-binary Rust webapp: **Axum** HTTP
server + **Leptos** server-side-rendered UI + **SQLite** storage. No
JavaScript framework, no build step beyond `cargo build`, no sign-in
(v1 is single-user, local-first).

Spark — the orchestrator — holds the context and routes every chat
message to a specialist **Minimind**. Around that core sit the ideas
Jojo took as inspiration from OpenDots (written here as 100% original
Rust code, clean-room): **Spaces** (a document workspace), specialist
coworkers, **review-before-save**, and per-Minimind tool connections —
plus MF Labs' own anti-bloat layer: **custom app connectors** and
**iFrame embeds**, so future capabilities ship as independent FastAPI
wrappers instead of growing the core.

- Product: MF Labs – Miniminds · Company: Made Forward Co
- Repo: https://github.com/MadeForwardCo/MF-Labs-Miniminds
- Branding: see [BRANDING.md](BRANDING.md) (what was found on
  madeforward.vercel.app, and — honestly labelled — what was chosen
  when the site exposed no extractable palette or logo file)
- Licence: Apache-2.0 (see [LICENSE](LICENSE))

## What's inside (v1)

| Area | What works |
| --- | --- |
| **Console / LLM Preview** | Chat with Spark (thread persisted in SQLite), quick-task chips, a visible routing decision card with per-Minimind probabilities, the routing strip (signal → decision → Minimind → output) under the header on every tab, model status, last output, message log |
| **Structure** | Spark centre card + named Minimind cards (status dot, harness badge). Click a Minimind → inspector with role, instructions, MCP connections, connectors — and the **harness picker** (LangGraph default / n8n / Langflow-prototype) |
| **Miniminds** | Roster seeded with mf-mm-cassey (SEO), mf-mm-thadeus (coding), mf-mm-johnella (creative), mf-mm-ezra (bug hunter), mf-mm-nazh (penetration tester) + placeholders for digital_marketing, deep_research, competitor_research, scraping, seo_advanced_strategy. Full CRUD: name, family, role, instructions, harness, enabled |
| **Spaces & Pages** | Spaces CRUD; Pages CRUD inside a Space (markdown body, rendered view + editor), all persisted |
| **Reviews** | Review-before-save: a Minimind (or you) proposes a draft → standout card in chat and on the Reviews page → **Approve & save** creates the page, **Decline** discards it. Chat shortcut: start a message with `draft: Title :: body` |
| **Connectors** | First-class Custom App Connectors registry: add/edit/enable/disable, type (FastAPI wrapper / MCP server / REST API / iFrame embed), base URL, health-check path, auth by env-var **name only** (never a secret value), assignment to Miniminds, and a **Check** button that really pings the health endpoint and records status + last-checked |
| **Wrappers & Embeds** | The bloat meter (native core vs the 10 GB floor), the connectors table (health dot, Check, enable toggle), and the embed registry: register an app URL and view it in a framed iFrame panel. Ships with the example wrapper registered as both a connector and an embed |
| **MCP** | MCP connection registry (stdio/http, command or URL), assignable per Minimind |
| **Deployment** | Tasks-today counter, fleet lists (Miniminds + connectors), KPI cards |

Routing is a transparent Laya-style reflex stub: keyword scoring per
family, normalised into probabilities you can inspect. Replies come
from an OpenAI-compatible model endpoint when configured
(`MODEL_API_URL` / `MODEL_NAME`); when it isn't, replies are a clearly
labelled **offline stub** — the app never fakes a live model.

## Run it locally

```bash
export PATH="$HOME/.cargo/bin:$PATH"   # rustup toolchain (1.100.0, pinned in rust-toolchain.toml)
cd ~/workspace/mf-labs/miniminds/app
cargo run --release
# → http://127.0.0.1:8090
```

Configuration (environment variables):

| Variable | Default | Meaning |
| --- | --- | --- |
| `HOST` | `127.0.0.1` | bind address |
| `PORT` | `8090` | bind port |
| `DATA_DIR` | `.` | directory holding `miniminds.db` |
| `DATABASE_PATH` | — | full DB path (overrides `DATA_DIR`) |
| `MODEL_API_URL` | unset | OpenAI-compatible base URL, e.g. `http://127.0.0.1:11434/v1` |
| `MODEL_NAME` | `spark-local` | model name sent to the endpoint |

## Run inside Kiri

Kiri (libracoder/kiri) is a lightweight Docker Desktop alternative
written in Rust. It speaks the Docker Engine API, so the standard
`docker` CLI, Compose and buildx work through a `kiri` Docker context.
This project ships a multi-stage [Dockerfile](Dockerfile) (Rust builder
→ slim Debian runtime, non-root user, DB on a volume) and a
[compose.yml](compose.yml).

```bash
cd ~/workspace/mf-labs/miniminds/app

# Build the image through Kiri
docker --context kiri build -t mf-labs-miniminds .

# Run the core on its own
docker --context kiri compose up -d

# …or core + the example FastAPI wrapper (optional profile)
docker --context kiri compose --profile wrapper up -d

# Status / logs / stop
docker --context kiri compose ps
docker --context kiri compose logs -f miniminds
docker --context kiri compose down        # data survives in the miniminds-data volume
```

Then open **http://127.0.0.1:8090** in the browser inside Kiri.

The same commands work with plain Docker — just drop `--context kiri`.

Notes for container use:

- The SQLite database lives in the named volume `miniminds-data`
  (mounted at `/data`, via `DATA_DIR`), so data survives restarts.
- To give Spark a live model, set `MODEL_API_URL` / `MODEL_NAME` in
  your shell before `compose up` (compose passes them through).
- The seeded example connector/embed point at `http://127.0.0.1:8091`
  (the wrapper on the host). If you run the wrapper as the compose
  `wrapper` service instead, edit the seeded connector and embed in
  the UI to use `http://wrapper:8091` — inside the compose network
  that's where the wrapper answers.

## The example FastAPI wrapper

`wrappers/example-wrapper/` is a small standalone Python service (SEO
title check + word count) proving the wrapper pattern: the core calls
it by API, embeds its UI by iFrame, and works fine while it's stopped.

```bash
cd wrappers/example-wrapper
source .venv/bin/activate          # venv is pre-created; or: python3 -m venv .venv && pip install -r requirements.txt
uvicorn main:app --host 127.0.0.1 --port 8091
# UI: http://127.0.0.1:8091/   Health: http://127.0.0.1:8091/health
```

With the wrapper running, press **Check** on the seeded
"Example FastAPI Wrapper" connector (Connectors page, or the
Wrappers & Embeds tab) and its health flips to **up**.

## API (JSON)

Everything the UI does is also an API: `/api/health`,
`/api/miniminds` (+`/{id}`), `/api/spaces` (+`/{id}`, `/{id}/pages`),
`/api/pages/{id}`, `/api/chat`, `/api/messages`,
`/api/decisions/last`, `/api/reviews` (+`/{id}/approve`,
`/{id}/decline`), `/api/mcp` (+`/{id}`), `/api/connectors`
(+`/{id}`, `/{id}/check`), `/api/embeds` (+`/{id}`),
`/api/deployment`.

## Development & verification

Built with [rust-anything](https://github.com/erkamyaman/rust-anything)
as the writing gate, per Jojo's instruction: it was installed pinned
from the scanned clone (`cargo install --path`, v5.1.1, no `setup`),
and `rust-anything analyze` was run on this project (output in
[docs/rust-anything-analyze.md](docs/rust-anything-analyze.md) — it
reads the project as an already-Rust core plus the Python wrapper,
which it advises keeping in Python; that is exactly the architecture).
`rust-anything gate` itself needs a porting project
(`rust-anything.json` from `bridge`), which a greenfield Rust codebase
doesn't have, so gate's component checks were applied directly:

- `cargo fmt --check` — clean
- `cargo clippy --all-targets` — 0 warnings
- `cargo test` — **17 passed, 0 failed** (5 unit: routing/stub/health;
  12 integration: full HTTP CRUD for Miniminds, Spaces/Pages,
  Connectors, Embeds, MCP; chat routing with decision; review
  approve-creates-page / decline-discards; health check up *and* down;
  harness picker + connector toggle forms; all HTML routes render)
- unsafe-code check — `grep -rn unsafe src/ tests/` → 0
- stub check — no `todo!` / `unimplemented!` / TODO / FIXME in `src/`
- Live run (release binary + wrapper): all 21 checked routes returned
  200; chat routed SEO → mf-mm-cassey at 91%; a `draft:` message →
  review → approve created the page; the seeded connector's health
  check returned **up** against the running wrapper; the wrapper's
  `/health`, `/api/title-check` and `/api/word-count` were exercised
  directly. Native core estimate: **0.26 GB** of the 10 GB floor
  (release binary 9.9 MB + 256 MB runtime allowance).

The Dockerfile could not be image-built in the build VM (no Docker or
Kiri daemon there — `docker` CLI absent); it was verified by
inspection. First `docker --context kiri build` happens on Jojo's
machine.

## Jojo's smoke-test checklist (human pass)

1. `cargo run --release` (or Kiri compose up) → open
   http://127.0.0.1:8090 — header shows the MF monogram, the pills
   (Spark online · Routing · Lean core) and the routing strip.
2. Chat: send "Help me with SEO" — decision card routes to
   mf-mm-cassey with probabilities; reply is the labelled offline
   stub (until you set `MODEL_API_URL`).
3. Click a quick-task chip — it sends that message.
4. Chat: send `draft: Test :: hello` — a standout review card appears
   in chat; **Approve & save**, then find the page in Spaces.
   Propose another and **Decline** it.
5. Structure: click mf-mm-ezra — inspector opens; change its harness
   in the picker and save.
6. Start the example wrapper (above), go to Wrappers & Embeds, press
   **Check** on the example connector — health dot goes green; the
   wrapper's UI loads in the iFrame panel. Stop the wrapper, Check
   again — dot goes red, core keeps working.
7. Connectors: add your own app (name, type, base URL, health path),
   assign it to a Minimind, Check it.
8. Deployment: tasks-today counter moved; Miniminds fleet listed.
9. Resize the window to phone width — chat and tabs stack, nothing
   scrolls sideways, the chat input is never covered.
10. Restart the app — your data is still there (SQLite).

## Layout of this repo

```
Cargo.toml / Cargo.lock / rust-toolchain.toml
src/            lib.rs (router, chat pipeline) · db.rs (SQLite) ·
                routing.rs (Spark routing + responder) ·
                api.rs (JSON API) · web.rs / web2.rs (Leptos SSR UI)
tests/          integration tests (real HTTP, in-memory DB)
wrappers/       example-wrapper/ (FastAPI: main.py, requirements.txt, Dockerfile)
Dockerfile      multi-stage production image
compose.yml     core (+ optional wrapper profile)
BRANDING.md     Made Forward branding: findings + choices
docs/           rust-anything analyze output
```
