# Example FastAPI wrapper — optional service (compose profile "wrapper").
FROM python:3.12-slim
WORKDIR /app
COPY requirements.txt ./
RUN pip install --no-cache-dir -r requirements.txt \
    && useradd --system --uid 10001 wrapper
COPY main.py ./
USER wrapper
EXPOSE 8091
HEALTHCHECK --interval=30s --timeout=4s --start-period=5s \
    CMD python -c "import urllib.request; urllib.request.urlopen('http://127.0.0.1:8091/health', timeout=3)" || exit 1
CMD ["uvicorn", "main:app", "--host", "0.0.0.0", "--port", "8091"]
