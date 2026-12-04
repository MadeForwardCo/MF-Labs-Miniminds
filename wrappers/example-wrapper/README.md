# MF Labs – Example Wrapper: SEO Title Check

An example of the **MF Labs wrapper pattern** for Miniminds.

## What it is

This is a standalone FastAPI service that demonstrates how wrappers work in MF Labs – Miniminds:

- **Standalone service** — it runs as its own process, with its own dependencies and lifecycle.
- **Called by API** — the Rust core (Miniminds) calls this wrapper over HTTP (`/health`, `/api/title-check`, `/api/word-count`).
- **Embedded by iframe** — the core embeds this wrapper's UI (`GET /`) in an iframe, so humans interact with it inside the Miniminds console without the core needing to re-implement its UI.
- **Updates independently** — you can change, restart, or redeploy this wrapper without rebuilding or restarting the core. That is the anti-bloat rule in practice: only the organism core is native; anything Spark thinks with is an API wrapper, anything a human only looks at is an iframe/embed.

This example implements a simple SEO Title Check tool, but the same structure applies to any future wrapper (content tools, scrapers, marketing utilities, etc.).

## Endpoints

- `GET /` — Self-contained HTML UI (inline CSS/JS, no external assets) titled "MF Labs – Example Wrapper: SEO Title Check". Provides a form for title + optional keyword that calls the API below.
- `GET /health` — Health check:
  ```json
  {"status": "ok", "service": "example-wrapper", "version": "1.0.0"}
  ```
- `POST /api/title-check` — Check an SEO title:
  ```json
  // Request
  {"title": "Best SEO Services for Small Businesses", "keyword": "SEO Services"}
  // Response
  {
    "length": 38,
    "word_count": 6,
    "contains_keyword": true,
    "verdict": "ok",
    "suggestions": ["..."]
  }
  ```
  Verdict rules: `good` if 50–60 chars, `short` if <30, `long` if >60, else `ok`.

- `POST /api/word-count` — Count words in text:
  ```json
  // Request
  {"text": "Hello world. This is a test."}
  // Response
  {"words": 6, "characters": 28, "sentences": 2, "reading_time_seconds": 2}
  ```

## How to run

```bash
cd ~/workspace/mf-labs/miniminds/app/wrappers/example-wrapper

python3 -m venv .venv
source .venv/bin/activate
pip install -r requirements.txt

uvicorn main:app --host 127.0.0.1 --port 8091
```

Then open:

- **UI:** http://127.0.0.1:8091/
- **Health:** http://127.0.0.1:8091/health
- **API docs (FastAPI):** http://127.0.0.1:8091/docs

To stop, press `Ctrl+C` in the terminal running uvicorn.

## Notes

- The Miniminds core works fine with this wrapper stopped. Wrappers are optional, independently deployable add-ons — if a wrapper is down, the core simply shows it as unavailable / does not embed it, and the rest of the system keeps running.
- Port `8091` is the example port for this wrapper. Other wrappers should pick their own distinct ports.
- The `.venv` directory is local only and should be gitignored.
