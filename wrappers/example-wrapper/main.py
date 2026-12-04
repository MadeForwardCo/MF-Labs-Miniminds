"""MF Labs – Miniminds: Example Wrapper

A standalone FastAPI service demonstrating the wrapper pattern:
- The Rust core calls this service by API.
- The core embeds this service's UI by iframe.
- This wrapper updates independently of the core.
"""

from typing import Optional

from fastapi import FastAPI
from fastapi.responses import HTMLResponse
from pydantic import BaseModel

app = FastAPI(title="MF Labs – Example Wrapper", version="1.0.0")


class TitleCheckRequest(BaseModel):
    title: str
    keyword: Optional[str] = None


class WordCountRequest(BaseModel):
    text: str


@app.get("/health")
def health():
    return {"status": "ok", "service": "example-wrapper", "version": "1.0.0"}


@app.get("/", response_class=HTMLResponse)
def index():
    return HTML_PAGE


@app.post("/api/title-check")
def title_check(payload: TitleCheckRequest):
    title = payload.title or ""
    keyword = payload.keyword

    length = len(title)
    word_count = len(title.split()) if title.strip() else 0

    if keyword is None or keyword == "":
        contains_keyword = None
    else:
        contains_keyword = keyword.lower() in title.lower()

    # Verdict logic per spec:
    # "good" if 50–60 chars, "short" if <30, "long" if >60, else "ok"
    if 50 <= length <= 60:
        verdict = "good"
    elif length < 30:
        verdict = "short"
    elif length > 60:
        verdict = "long"
    else:
        verdict = "ok"

    suggestions: list[str] = []

    if length == 0:
        suggestions.append("Title is empty — add a descriptive title.")
    elif length < 30:
        suggestions.append(
            "Title is quite short. Aim for 50–60 characters to use the available SERP space."
        )
    elif length < 50:
        suggestions.append(
            "Title length is acceptable but could be expanded toward 50–60 characters for better coverage."
        )
    elif 50 <= length <= 60:
        suggestions.append("Title length is in the ideal 50–60 character range.")
    else:  # > 60
        suggestions.append(
            "Title is long and may be truncated in search results. Try to keep it at 60 characters or fewer."
        )

    if word_count < 4 and length > 0:
        suggestions.append("Consider using at least 4 words for a more descriptive title.")
    elif word_count > 12:
        suggestions.append("Title has many words — check if it can be tightened without losing meaning.")

    if keyword is not None and keyword != "":
        if contains_keyword:
            suggestions.append(f"Good — the title contains your target keyword '{keyword}'.")
        else:
            suggestions.append(
                f"The title does not contain your target keyword '{keyword}'. Consider including it naturally if relevant."
            )
    else:
        suggestions.append("No target keyword provided — add one to check keyword inclusion.")

    if title and title.strip() and title.strip()[0].islower():
        suggestions.append("Consider capitalizing the first letter of the title.")

    return {
        "length": length,
        "word_count": word_count,
        "contains_keyword": contains_keyword,
        "verdict": verdict,
        "suggestions": suggestions,
    }


@app.post("/api/word-count")
def word_count(payload: WordCountRequest):
    text = payload.text or ""
    characters = len(text)
    words_list = text.split() if text.strip() else []
    words = len(words_list)

    # Sentence count: split on ., !, ? — count non-empty segments ending with punctuation,
    # fallback to counting terminators.
    import re

    if text.strip():
        # Count sentence terminators
        sentences = len(re.findall(r"[.!?]+(?:\s|$)", text.strip()))
        if sentences == 0:
            sentences = 1 if words > 0 else 0
    else:
        sentences = 0

    reading_time_seconds = round(words / 200 * 60) if words else 0

    return {
        "words": words,
        "characters": characters,
        "sentences": sentences,
        "reading_time_seconds": reading_time_seconds,
    }


HTML_PAGE = """<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>MF Labs – Example Wrapper: SEO Title Check</title>
<style>
  * { box-sizing: border-box; }
  body {
    margin: 0;
    font-family: system-ui, -apple-system, Segoe UI, Roboto, Helvetica, Arial, sans-serif;
    background: #f6f7f9;
    color: #0C2436;
  }
  header {
    background: #0C2436;
    color: #fff;
    padding: 20px 24px;
    border-bottom: 4px solid #F59E0B;
  }
  header h1 {
    margin: 0;
    font-size: 20px;
    font-weight: 700;
    letter-spacing: 0.2px;
  }
  header p {
    margin: 6px 0 0;
    opacity: 0.9;
    font-size: 14px;
  }
  main {
    max-width: 720px;
    margin: 24px auto;
    padding: 0 16px 32px;
  }
  .card {
    background: #fff;
    border: 1px solid #e2e6ea;
    border-radius: 10px;
    padding: 20px;
    box-shadow: 0 2px 8px rgba(12,36,54,0.06);
  }
  label {
    display: block;
    font-weight: 600;
    margin: 14px 0 6px;
    font-size: 14px;
  }
  label:first-child { margin-top: 0; }
  input[type="text"] {
    width: 100%;
    padding: 10px 12px;
    border: 1px solid #cbd5e1;
    border-radius: 6px;
    font-size: 15px;
  }
  input[type="text"]:focus {
    outline: 2px solid #F59E0B;
    outline-offset: 1px;
    border-color: #F59E0B;
  }
  .hint {
    font-size: 12px;
    color: #64748b;
    margin-top: 4px;
  }
  button {
    margin-top: 18px;
    background: #F59E0B;
    color: #0C2436;
    border: none;
    padding: 11px 18px;
    border-radius: 6px;
    font-weight: 700;
    font-size: 15px;
    cursor: pointer;
    width: 100%;
  }
  button:hover { filter: brightness(1.05); }
  button:disabled { opacity: 0.6; cursor: wait; }
  #result {
    margin-top: 20px;
    display: none;
  }
  #result.visible { display: block; }
  .verdict {
    display: inline-block;
    padding: 4px 10px;
    border-radius: 999px;
    font-weight: 700;
    font-size: 13px;
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }
  .verdict.good { background: #dcfce7; color: #166534; }
  .verdict.ok { background: #fef3c7; color: #92400e; }
  .verdict.short, .verdict.long { background: #fee2e2; color: #991b1b; }
  .stats {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    margin: 14px 0;
  }
  .stat {
    background: #f8fafc;
    border: 1px solid #e2e8f0;
    border-radius: 8px;
    padding: 12px;
    text-align: center;
  }
  .stat b { display: block; font-size: 20px; color: #0C2436; }
  .stat span { font-size: 12px; color: #64748b; text-transform: uppercase; letter-spacing: 0.4px; }
  ul { margin: 8px 0 0 18px; padding: 0; }
  li { margin: 6px 0; line-height: 1.45; }
  pre {
    background: #0C2436;
    color: #e2e8f0;
    padding: 12px;
    border-radius: 8px;
    overflow: auto;
    font-size: 12px;
    margin-top: 16px;
  }
  footer {
    text-align: center;
    color: #64748b;
    font-size: 12px;
    padding: 16px;
  }
  .badge {
    display: inline-block;
    background: #F59E0B;
    color: #0C2436;
    font-weight: 700;
    font-size: 11px;
    padding: 2px 7px;
    border-radius: 999px;
    margin-left: 8px;
    vertical-align: middle;
  }
</style>
</head>
<body>
<header>
  <h1>MF Labs – Example Wrapper <span class="badge">v1.0.0</span></h1>
  <p>SEO Title Check — a standalone FastAPI wrapper for Miniminds</p>
</header>
<main>
  <div class="card">
    <form id="form">
      <label for="title">Page Title</label>
      <input type="text" id="title" placeholder="e.g. Best SEO Services for Small Businesses in 2026" required>
      <div class="hint">Ideal length: 50–60 characters</div>

      <label for="keyword">Target Keyword <span style="font-weight:400;color:#64748b">(optional)</span></label>
      <input type="text" id="keyword" placeholder="e.g. SEO services">
      
      <button type="submit" id="submitBtn">Check Title</button>
    </form>

    <div id="result">
      <div style="display:flex;align-items:center;gap:10px;">
        <strong>Verdict:</strong> <span id="verdict" class="verdict ok">ok</span>
      </div>
      <div class="stats">
        <div class="stat"><b id="length">0</b><span>Characters</span></div>
        <div class="stat"><b id="wordCount">0</b><span>Words</span></div>
        <div class="stat"><b id="containsKw">—</b><span>Has Keyword</span></div>
      </div>
      <strong>Suggestions</strong>
      <ul id="suggestions"></ul>
      <pre id="raw"></pre>
    </div>
  </div>
  <footer>MF Labs – Miniminds &middot; Example Wrapper &middot; Runs independently of the core</footer>
</main>
<script>
  const form = document.getElementById('form');
  const resultEl = document.getElementById('result');
  const verdictEl = document.getElementById('verdict');
  const lengthEl = document.getElementById('length');
  const wordCountEl = document.getElementById('wordCount');
  const containsKwEl = document.getElementById('containsKw');
  const suggestionsEl = document.getElementById('suggestions');
  const rawEl = document.getElementById('raw');
  const btn = document.getElementById('submitBtn');

  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    btn.disabled = true;
    btn.textContent = 'Checking…';
    const title = document.getElementById('title').value;
    const keywordRaw = document.getElementById('keyword').value.trim();
    const keyword = keywordRaw ? keywordRaw : null;
    try {
      const res = await fetch('/api/title-check', {
        method: 'POST',
        headers: {'Content-Type': 'application/json'},
        body: JSON.stringify({title, keyword})
      });
      const data = await res.json();
      verdictEl.textContent = data.verdict;
      verdictEl.className = 'verdict ' + data.verdict;
      lengthEl.textContent = data.length;
      wordCountEl.textContent = data.word_count;
      containsKwEl.textContent = data.contains_keyword === null ? '—' : (data.contains_keyword ? 'Yes' : 'No');
      suggestionsEl.innerHTML = '';
      (data.suggestions || []).forEach(s => {
        const li = document.createElement('li');
        li.textContent = s;
        suggestionsEl.appendChild(li);
      });
      rawEl.textContent = JSON.stringify(data, null, 2);
      resultEl.classList.add('visible');
    } catch (err) {
      rawEl.textContent = 'Error: ' + err.message;
      resultEl.classList.add('visible');
    } finally {
      btn.disabled = false;
      btn.textContent = 'Check Title';
    }
  });
</script>
</body>
</html>
"""
