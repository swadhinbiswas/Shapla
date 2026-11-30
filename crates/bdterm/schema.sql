PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

-- ───────────── registry & provenance ─────────────
CREATE TABLE IF NOT EXISTS sources (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    domain          TEXT NOT NULL,
    url             TEXT NOT NULL,
    method          TEXT NOT NULL,        -- json | html | xlsx | pdf | rss | import
    license         TEXT NOT NULL,
    verified        INTEGER NOT NULL,     -- 1 = checked live, 0 = from memory, verify before relying
    stale_after_sec INTEGER NOT NULL      -- drives the freshness dot
);

-- Raw payload is stored BEFORE parsing so parser fixes can replay history.
CREATE TABLE IF NOT EXISTS raw_payloads (
    id           INTEGER PRIMARY KEY,
    source_id    TEXT NOT NULL REFERENCES sources(id),
    url          TEXT NOT NULL,
    content_type TEXT,
    sha256       TEXT NOT NULL,
    bytes        INTEGER NOT NULL,
    path         TEXT NOT NULL,           -- file under data/raw/
    fetched_at   TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_raw_source ON raw_payloads(source_id, fetched_at);

CREATE TABLE IF NOT EXISTS http_cache (
    url           TEXT PRIMARY KEY,
    etag          TEXT,
    last_modified TEXT,
    updated_at    TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS source_health (
    source_id   TEXT PRIMARY KEY REFERENCES sources(id),
    last_run_at TEXT NOT NULL,
    last_ok_at  TEXT,
    ok          INTEGER NOT NULL,
    rows        INTEGER NOT NULL DEFAULT 0,
    millis      INTEGER NOT NULL DEFAULT 0,
    error       TEXT
);

-- ───────────── generic time series (FX, power, macro, prices …) ─────────────
-- Every record carries source_id, fetched_at and as_of.
CREATE TABLE IF NOT EXISTS observations (
    source_id  TEXT NOT NULL REFERENCES sources(id),
    series     TEXT NOT NULL,             -- e.g. bb.fx.USD.c1, wb.gdp_growth, power.bpdb.demand_mw
    as_of      TEXT NOT NULL,             -- ISO date/time the value refers to
    dims       TEXT NOT NULL DEFAULT '',  -- extra key, e.g. station or commodity
    value      REAL NOT NULL,
    unit       TEXT NOT NULL DEFAULT '',
    parsed     INTEGER NOT NULL DEFAULT 0,-- 1 = extracted from PDF/HTML, label as parsed in UI
    fetched_at TEXT NOT NULL,
    raw_id     INTEGER REFERENCES raw_payloads(id),
    PRIMARY KEY (source_id, series, as_of, dims)
);
CREATE INDEX IF NOT EXISTS ix_obs_series ON observations(series, as_of);

-- ───────────── typed tables ─────────────
CREATE TABLE IF NOT EXISTS quakes (
    id         TEXT PRIMARY KEY,
    source_id  TEXT NOT NULL,
    time       TEXT NOT NULL,
    magnitude  REAL,
    place      TEXT,
    lat        REAL,
    lon        REAL,
    depth_km   REAL,
    fetched_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS weather_hourly (
    source_id  TEXT NOT NULL,
    location   TEXT NOT NULL,
    ts         TEXT NOT NULL,
    temp_c     REAL,
    precip_mm  REAL,
    fetched_at TEXT NOT NULL,
    PRIMARY KEY (source_id, location, ts)
);

-- Text of PDF/HTML bulletins (FFWC, DAM, BPDB). Source for later table parsing.
CREATE TABLE IF NOT EXISTS doc_text (
    source_id  TEXT NOT NULL,
    url        TEXT NOT NULL,
    kind       TEXT NOT NULL,
    title      TEXT,
    as_of      TEXT,
    text       TEXT NOT NULL,
    fetched_at TEXT NOT NULL,
    raw_id     INTEGER REFERENCES raw_payloads(id),
    PRIMARY KEY (source_id, url)
);

-- Headline + link + snippet only. Never store full article bodies.
CREATE TABLE IF NOT EXISTS news_items (
    feed       TEXT NOT NULL,
    link       TEXT NOT NULL,
    title      TEXT NOT NULL,
    published  TEXT,
    summary    TEXT,
    fetched_at TEXT NOT NULL,
    PRIMARY KEY (feed, link)
);

CREATE TABLE IF NOT EXISTS geo_boundaries (
    level     INTEGER NOT NULL,           -- 1 division, 2 district, 3 upazila/city corp
    pcode     TEXT NOT NULL,
    name      TEXT NOT NULL,
    parent    TEXT,
    geojson   TEXT NOT NULL,
    source_id TEXT NOT NULL,
    PRIMARY KEY (level, pcode)
);

-- Boundary fixes layered on top of HDX/BBS data (dataset is flagged "needs improvements").
CREATE TABLE IF NOT EXISTS geo_fixes (
    level INTEGER NOT NULL, pcode TEXT NOT NULL, geojson TEXT NOT NULL, note TEXT,
    PRIMARY KEY (level, pcode)
);

-- ───────────── per-domain views ─────────────
CREATE VIEW IF NOT EXISTS v_fx          AS SELECT * FROM observations WHERE series LIKE 'bb.fx.%';
CREATE VIEW IF NOT EXISTS v_remittance  AS SELECT * FROM observations WHERE series LIKE 'bb.remit%' OR series = 'wb.remittances_usd';
CREATE VIEW IF NOT EXISTS v_power       AS SELECT * FROM observations WHERE series LIKE 'power.%';
CREATE VIEW IF NOT EXISTS v_flood       AS SELECT * FROM observations WHERE series LIKE 'flood.%';
CREATE VIEW IF NOT EXISTS v_food        AS SELECT * FROM observations WHERE series LIKE 'food.%';
CREATE VIEW IF NOT EXISTS v_macro       AS SELECT * FROM observations WHERE series LIKE 'wb.%' OR series LIKE 'imf.%';
CREATE VIEW IF NOT EXISTS v_global      AS SELECT * FROM observations WHERE series LIKE 'fred.%';
CREATE VIEW IF NOT EXISTS v_stocks      AS SELECT * FROM observations WHERE series LIKE 'dse.%' OR series LIKE 'cse.%';
