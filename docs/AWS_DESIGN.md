# AWS production design

This document describes how Shapla would run on AWS. The local setup is complete and tested. The cloud design below is a plan, not a claim that everything is deployed. The Terraform skeleton in `infra/terraform/` builds the first piece of it, the versioned dataset bucket.

The design follows the same bronze, silver and gold layers used by `shapla-etl`. Nothing in the cloud path changes the logic. It only moves storage, scheduling and serving into managed services.

## Architecture

```mermaid
flowchart LR
    SRC[Public feeds<br/>DSE, BB, WB, IMF, RSS, USGS, Open-Meteo] --> MWAA[Amazon MWAA<br/>Airflow DAG]
    MWAA --> ECS[ECS Fargate<br/>shapla-etl task]
    ECS --> S3[(S3 data lake<br/>bronze / silver / gold)]
    S3 --> GLUE[AWS Glue<br/>crawler and catalog]
    GLUE --> ATHENA[Athena<br/>ad hoc SQL]
    ECS --> RDS[(RDS PostgreSQL<br/>serving store)]
    RDS --> API[ECS Fargate<br/>FastAPI service]
    API --> CF[CloudFront<br/>static site]
    S3 --> CF
    API --> CW[CloudWatch<br/>logs and metrics]
    ECS --> CW
    MWAA --> CW
```

## Data lake on S3

One bucket holds three prefixes. Versioning is on, and public access is blocked. All objects carry the manifest checksum from the local pipeline.

| Prefix | Content | Lifecycle |
| --- | --- | --- |
| `bronze/<date>/` | Immutable raw payloads and `.meta.json` files | Move to Glacier after 90 days, keep for 3 years |
| `silver/<date>/` | Typed CSV tables and quality flags | Keep 1 year in Standard, then Glacier |
| `gold/<date>/` | Factor tables and serving snapshots | Keep 90 days, delete older |
| `dataset/v1/` | Published `bdq-data` release with manifest | Never expire, this is the public artifact |
| `reports/` | Dated Markdown studies | Never expire |

The bucket policy allows reads only from the API role and the Airflow execution role. Researchers get access through a separate read-only role. The public dataset release can be mirrored to a second bucket with a bucket policy when redistribution terms are cleared.

## Serving store on RDS PostgreSQL

SQLite is fine on one machine. A shared dashboard needs Postgres. The serving schema has four small tables: `snapshots`, `quotes`, `factors` and `layer_meta`. The Rust `Cache` trait stays the same. A Postgres implementation replaces the SQLite one behind that trait, so no page or engine changes.

Start with `db.t4g.small`, 20 GB of storage, Multi-AZ off in development and on in production. Enable automated backups with a 7 day retention window. Put the database in private subnets with no public endpoint. Credentials live in Secrets Manager and rotate every 30 days.

If query volume grows later, the same tables can be loaded into ClickHouse or Redshift. The CSV and Parquet artifacts are already compatible with both.

## Compute and scheduling

Amazon MWAA runs the Airflow DAG in `orchestration/dags/shapla_daily.py`. The schedule is Sunday to Thursday, twice a day, in Asia/Dhaka time. UTC needs a cron of `47 20,22 * * 0-4` for 02:47 and 04:07 BST. The DAG has five tasks with retries, an SLA and email alerts.

The ETL and research tasks run as ECS Fargate tasks using the same container image as the terminal binary. Each task gets 1 vCPU and 2 GB of memory. Tasks are stateless and read or write S3 and RDS only. A task never runs for more than 15 minutes, and the service alarm fires if it does.

The FastAPI service runs as a second ECS Fargate service behind an Application Load Balancer. It serves `/health`, `/frictions`, `/dataset/*`, `/risk`, `/report`, `/metrics` and `/paper-ledger`. Desired count is 2 in production and 1 in development. Autoscaling is based on CPU above 60 percent and request count per target.

## Networking

A VPC with two AZs has one public and one private subnet in each. The public subnets hold the ALB and NAT gateways. The private subnets hold ECS tasks, MWAA and RDS. Security groups allow only the paths shown in the diagram. There is no direct internet access to the database or to the worker tasks.

A single NAT gateway is acceptable in development. Production uses one gateway per AZ. VPC endpoints for S3 and CloudWatch reduce data transfer cost and keep traffic inside the AWS network.

## Static site

CloudFront serves `site/index.html` from the S3 dataset bucket using origin access control. The site has no server side code and no API keys. Route 53 holds the DNS record, and ACM issues the certificate in `us-east-1` for CloudFront. Cache headers are short, five minutes, because the dashboard is regenerated daily.

## Observability

CloudWatch Logs receives structured JSON logs from ECS and MWAA. CloudWatch Metrics receives the Prometheus counters from the FastAPI service through the embedded metrics format or a sidecar. Alarms cover:

- ETL task failure or duration above 15 minutes
- API 5xx rate above 1 percent for 5 minutes
- Any source freshness marker older than four times its TTL
- Dataset verifier failure in CI
- Unusual growth in quality issue counts between runs

A single dashboard shows pipeline status, source freshness, API latency and dataset row counts. CloudTrail records all management events in the account.

## Security and cost notes

Least privilege IAM roles are separate for MWAA, the ETL task and the API task. Secrets never appear in the repo or in task definitions. KMS encrypts the S3 bucket, RDS storage and Secrets Manager values. The dataset bucket has versioning and a bucket policy that blocks public reads by default.

A rough monthly estimate for the development setup is 50 to 90 USD: MWAA is the largest line, followed by NAT gateway hours and RDS. Using a self hosted Airflow container on ECS would cut that, but MWAA is chosen here because the role asks for managed orchestration experience. Turn resources off outside trading hours in development to reduce cost.

## Deployment order

1. Apply `infra/terraform/main.tf` to create the versioned S3 bucket and its access block.
2. Add private subnets, NAT and security groups in a second Terraform module.
3. Create RDS PostgreSQL in the private subnets and store the password in Secrets Manager.
4. Build and push the ETL and API container images to ECR.
5. Register the two ECS task definitions and services.
6. Create the MWAA environment and attach the DAG folder from S3.
7. Set the CloudFront distribution and Route 53 record.
8. Run `make check` in CI, then trigger the DAG manually once and verify the S3 manifests and the API health endpoint.

Each step is a separate pull request. The CI workflow already runs formatting, lint, tests, dataset verification and the ETL smoke path before a deployment is allowed.

## What is not done yet

The Terraform file only creates the dataset bucket. RDS, ECR, ECS, MWAA, CloudFront and the alarms are described here but not yet written as code. The API currently reads from disk, not from PostgreSQL. These are deliberate gaps so that the repo does not claim a deployment it has not run. Treat this document as the design that the next round of work implements.
