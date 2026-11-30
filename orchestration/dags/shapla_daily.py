"""Airflow DAG: daily Shapla data pipeline.

Schedule: Sun-Thu 02:47 and 04:07 Asia/Dhaka (DSE trading days).
Tasks:
  1. etl_bronze  - immutable raw payloads + checksums
  2. etl_silver  - typed tables + quality gates
  3. etl_gold    - features + serving cache
  4. research    - paper ledger + report + static site
  5. verify      - checksums and tests
"""

from __future__ import annotations

from datetime import datetime, timedelta

from airflow import DAG
from airflow.operators.bash import BashOperator

DEFAULT_ARGS = {
    "owner": "shapla",
    "retries": 2,
    "retry_delay": timedelta(minutes=5),
    "email_on_failure": True,
}

with DAG(
    dag_id="shapla_daily",
    description="Bangladesh market data pipeline",
    start_date=datetime(2026, 11, 1),
    schedule="47 2,4 * * 0-4",  # Asia/Dhaka cron (UTC+6); adjust for your scheduler tz
    catchup=False,
    default_args=DEFAULT_ARGS,
    tags=["shapla", "bd-quant", "data-engineering"],
) as dag:
    etl_bronze = BashOperator(
        task_id="etl_bronze",
        bash_command="shapla-etl --data-dir {{ params.data_dir }} --stage bronze --live",
    )
    etl_silver = BashOperator(
        task_id="etl_silver",
        bash_command="shapla-etl --data-dir {{ params.data_dir }} --stage silver",
    )
    etl_gold = BashOperator(
        task_id="etl_gold",
        bash_command="shapla-etl --data-dir {{ params.data_dir }} --stage gold",
    )
    research = BashOperator(
        task_id="research",
        bash_command="shapla-app --data-dir {{ params.data_dir }} --dse-live --once all",
    )
    verify = BashOperator(
        task_id="verify",
        bash_command="python3 bdq-data/verify.py && python3 -m unittest discover -s bdquant/tests",
    )

    etl_bronze >> etl_silver >> etl_gold >> research >> verify
