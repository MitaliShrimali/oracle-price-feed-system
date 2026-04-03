# 🚀 Oracle Price Feed System

A high-performance oracle integration and price aggregation system designed for perpetual futures DEXs.  
This project combines **on-chain validation** with **off-chain aggregation** to deliver reliable, manipulation-resistant price feeds suitable for production-grade trading systems.

---

## 📌 Overview

This system ingests price data from multiple oracle sources (**Pyth** and **Switchboard**), applies consensus-based validation, and exposes both **real-time** and **historical** price data via REST APIs and WebSocket streams.

### 🎯 Goals

- High data integrity  
- Low-latency access  
- Fault tolerance under oracle failures  
- Resistance to manipulation and outliers  

---

## 🧱 Architecture

The system is composed of three core layers:

### 1️⃣ On-Chain Layer (Anchor Program)
- Oracle validation logic  
- Consensus enforcement rules  
- Price integrity checks:
  - Staleness validation  
  - Confidence threshold checks  
  - Exponent consistency  

### 2️⃣ Off-Chain Backend (Rust)
- Multi-source oracle ingestion  
- Median-based aggregation with outlier filtering  
- Redis caching for low-latency reads  
- PostgreSQL for historical persistence  
- Circuit breaker for unreliable sources  
- Automatic failover handling  

### 3️⃣ API Layer
- REST APIs for querying price data  
- WebSocket for real-time streaming  
- Internal endpoints for mark price consumption  

---

## 📦 Repository Structure

```text
oracle_program/
  └── oracle_integration/    # Anchor smart contract

backend/
  ├── oracle_service/        # Rust backend service
  └── aggregator/            # Consensus logic

database/                    # Schema and migrations
docs/                        # Technical documentation
scripts/                     # Test and benchmark scripts
frontend/                    # React dashboard

⚙️ Tech Stack
Rust — backend services & aggregation engine
Anchor — Solana smart contracts
PostgreSQL — historical data storage
Redis — caching layer
WebSocket + REST APIs — real-time + query interface
Docker — local infrastructure

⚡ Quick Start

1️⃣ Start Infrastructure
docker compose up -d

2️⃣ Start Backend Service
cd backend/oracle_service

Set environment variable (Windows PowerShell)
$env:ORACLE_CONFIG_PATH="$PWD\oracle_service.toml"

Run the service
cargo run

🌐 Backend will run on:
http://127.0.0.1:8080

📡 API Endpoints
REST APIs
GET /oracle/price/:symbol        # Latest price
GET /oracle/prices               # All symbols
GET /oracle/history/:symbol      # Historical data
GET /oracle/sources/:symbol      # Source breakdown
GET /oracle/health               # System health

WebSocket
ws://127.0.0.1:8080/oracle/ws

Events
price_update
health_alert
confidence_change
large_price_move

🧪 Testing

Run full integration test suite:

powershell -ExecutionPolicy Bypass -File .\scripts\run_integration_tests.ps1

📊 Benchmarking

Measure API latency:

powershell -ExecutionPolicy Bypass -File .\scripts\benchmark_oracle_api.ps1 `
  -BaseUrl "http://127.0.0.1:8080" `
  -Requests 500

🗄️ Database

The system uses PostgreSQL for historical storage.

Migrations

database/001_init_oracle_tables.sql
database/002_backfill_compat_views.sql

✨ Key Features
Multi-oracle aggregation (Pyth + Switchboard)
Median-based consensus with outlier rejection
Confidence-aware validation
Staleness and exponent consistency checks
Circuit breaker for unreliable sources
Redis-backed low-latency reads
Real-time streaming via WebSocket
Historical data tracking

📚 Documentation

Detailed technical documentation is available in the docs/ folder:

System architecture & operations
Smart contract design & security
Performance benchmarks
Failover behavior
Testnet integration report

🚀 Deployment (Overview)

For production deployment:

Deploy backend on container platforms (Railway, Render, etc.)
Use managed PostgreSQL and Redis
Configure environment variables securely
Expose APIs via HTTPS
Enable real oracle integrations via configuration

📝 Notes
Default mode is mock for local testing
Real oracle integration can be enabled via config
System is extensible for additional symbols and data sources


👨‍💻 Author

Built as a full-stack oracle integration system demonstrating:

Distributed system design
Blockchain integration (Solana / Anchor)
Backend engineering in Rust
Real-time data systems