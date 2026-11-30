# Shapla data platform on AWS.
#
# This module creates the foundations described in docs/AWS_DESIGN.md.
# Apply with: terraform init && terraform plan && terraform apply
# It is a reviewed design, not a claim that the stack is live.

terraform {
  required_version = ">= 1.6"
  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.0"
    }
  }
}

variable "region" {
  description = "AWS region for the data platform"
  type        = string
  default     = "ap-southeast-1"
}

variable "bucket_name" {
  description = "Name of the versioned dataset bucket"
  type        = string
  default     = "shapla-bdq-data"
}

variable "environment" {
  description = "Deployment environment"
  type        = string
  default     = "dev"
}

provider "aws" {
  region = var.region
}

data "aws_availability_zones" "available" {
  state = "available"
}

locals {
  common_tags = {
    project     = "shapla"
    environment = var.environment
    managed_by  = "terraform"
  }
}

# ---------------------------------------------------------------------------
# Data lake
# ---------------------------------------------------------------------------

resource "aws_s3_bucket" "dataset" {
  bucket = var.bucket_name
  tags   = local.common_tags
}

resource "aws_s3_bucket_versioning" "dataset" {
  bucket = aws_s3_bucket.dataset.id
  versioning_configuration {
    status = "Enabled"
  }
}

resource "aws_s3_bucket_server_side_encryption_configuration" "dataset" {
  bucket = aws_s3_bucket.dataset.id
  rule {
    apply_server_side_encryption_by_default {
      sse_algorithm = "AES256"
    }
  }
}

resource "aws_s3_bucket_public_access_block" "dataset" {
  bucket                  = aws_s3_bucket.dataset.id
  block_public_acls       = true
  block_public_policy     = true
  ignore_public_acls      = true
  restrict_public_buckets = true
}

# Bronze payloads move to cheap storage after 90 days.
resource "aws_s3_bucket_lifecycle_configuration" "dataset" {
  bucket = aws_s3_bucket.dataset.id

  rule {
    id     = "bronze-archive"
    status = "Enabled"
    filter { prefix = "bronze/" }
    transition {
      days          = 90
      storage_class = "GLACIER"
    }
  }

  rule {
    id     = "gold-cleanup"
    status = "Enabled"
    filter { prefix = "gold/" }
    expiration { days = 180 }
  }
}

# ---------------------------------------------------------------------------
# Networking
# ---------------------------------------------------------------------------

resource "aws_vpc" "main" {
  cidr_block           = "10.20.0.0/16"
  enable_dns_hostnames = true
  enable_dns_support   = true
  tags                 = merge(local.common_tags, { Name = "shapla-vpc" })
}

resource "aws_subnet" "private" {
  count             = 2
  vpc_id            = aws_vpc.main.id
  cidr_block        = cidrsubnet(aws_vpc.main.cidr_block, 8, count.index)
  availability_zone = data.aws_availability_zones.available.names[count.index]
  tags              = merge(local.common_tags, { Name = "shapla-private-${count.index}" })
}

resource "aws_security_group" "data" {
  name        = "shapla-data-sg"
  description = "Private access for ECS and RDS"
  vpc_id      = aws_vpc.main.id

  egress {
    from_port   = 0
    to_port     = 0
    protocol    = "-1"
    cidr_blocks = ["0.0.0.0/0"]
  }

  tags = local.common_tags
}

# ---------------------------------------------------------------------------
# Serving store
# ---------------------------------------------------------------------------

resource "aws_db_subnet_group" "private" {
  name       = "shapla-private"
  subnet_ids = aws_subnet.private[*].id
  tags       = local.common_tags
}

resource "aws_security_group" "rds" {
  name        = "shapla-rds-sg"
  description = "PostgreSQL access from the data security group"
  vpc_id      = aws_vpc.main.id

  ingress {
    from_port       = 5432
    to_port         = 5432
    protocol        = "tcp"
    security_groups = [aws_security_group.data.id]
  }

  tags = local.common_tags
}

resource "aws_db_instance" "serving" {
  identifier              = "shapla-serving-${var.environment}"
  engine                  = "postgres"
  engine_version          = "16"
  instance_class          = "db.t4g.small"
  allocated_storage       = 20
  storage_encrypted       = true
  db_name                 = "shapla"
  username                = "shapla"
  password                = var.db_password
  db_subnet_group_name    = aws_db_subnet_group.private.name
  vpc_security_group_ids  = [aws_security_group.rds.id]
  publicly_accessible     = false
  skip_final_snapshot     = var.environment != "prod"
  multi_az                = var.environment == "prod"
  backup_retention_period = 7
  tags                    = local.common_tags
}

variable "db_password" {
  description = "Database password, supplied at apply time or by CI"
  type        = string
  sensitive   = true
  default     = "change-me-in-real-deployments"
}

# ---------------------------------------------------------------------------
# Container images
# ---------------------------------------------------------------------------

resource "aws_ecr_repository" "etl" {
  name                 = "shapla-etl"
  image_tag_mutability = "MUTABLE"
  tags                 = local.common_tags
}

resource "aws_ecr_repository" "api" {
  name                 = "shapla-api"
  image_tag_mutability = "MUTABLE"
  tags                 = local.common_tags
}

output "dataset_bucket" {
  description = "S3 bucket holding the versioned dataset"
  value       = aws_s3_bucket.dataset.id
}

output "database_endpoint" {
  description = "Private RDS endpoint for the serving store"
  value       = aws_db_instance.serving.address
  sensitive   = true
}

output "etl_repository" {
  value = aws_ecr_repository.etl.repository_url
}

output "api_repository" {
  value = aws_ecr_repository.api.repository_url
}
