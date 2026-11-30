-- Convert the checksummed CSV interchange to typed Parquet with DuckDB.
-- Usage: duckdb -c ".read bdq-data/to_parquet.sql"
-- Paths are relative to the repository root.

CREATE DIRECTORY IF NOT EXISTS 'bdq-data/parquet';

COPY (
    SELECT
        date,
        index,
        CAST(close AS DOUBLE) AS close
    FROM read_csv_auto('bdq-data/v1/index_prices.csv', header = true)
    ORDER BY date, index
) TO 'bdq-data/parquet/index_prices.parquet' (FORMAT PARQUET);

COPY (
    SELECT
        symbol,
        name,
        sector,
        category,
        CAST(close AS DOUBLE) AS close,
        CAST(prev_close AS DOUBLE) AS prev_close,
        CAST(open AS DOUBLE) AS open,
        CAST(day_high AS DOUBLE) AS day_high,
        CAST(day_low AS DOUBLE) AS day_low,
        CAST(change_pct AS DOUBLE) AS change_pct,
        CAST(volume AS DOUBLE) AS volume,
        CAST(turnover AS DOUBLE) AS turnover,
        CAST(trades AS BIGINT) AS trades,
        CAST(week52_high AS DOUBLE) AS week52_high,
        CAST(week52_low AS DOUBLE) AS week52_low
    FROM read_csv_auto('bdq-data/v1/snapshot_prices.csv', header = true)
    ORDER BY symbol
) TO 'bdq-data/parquet/snapshot_prices.parquet' (FORMAT PARQUET);

COPY (
    SELECT
        name,
        unit,
        period,
        CAST(value AS DOUBLE) AS value,
        source
    FROM read_csv_auto('bdq-data/v1/macro.csv', header = true)
    ORDER BY name, period
) TO 'bdq-data/parquet/macro.parquet' (FORMAT PARQUET);
