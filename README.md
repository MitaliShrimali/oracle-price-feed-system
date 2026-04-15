# 🚀 Oracle Price Feed System

![Rust](https://img.shields.io/badge/Rust-Backend-orange)
![Solana](https://img.shields.io/badge/Solana-Anchor-blueviolet)
![Node.js](https://img.shields.io/badge/API-Node.js-green)
![PostgreSQL](https://img.shields.io/badge/DB-PostgreSQL-blue)
![Redis](https://img.shields.io/badge/Cache-Redis-red)
![Docker](https://img.shields.io/badge/DevOps-Docker-blue)
![Status](https://img.shields.io/badge/Status-Active-success)

A manipulation-resistant oracle aggregation system for perpetual futures DEXs, combining Pyth and Switchboard feeds with low-latency (<500ms) price updates and real-time streaming APIs.

---

## 🎯 Features

- Multi-Oracle Aggregation (Pyth + Switchboard)
- Median-based consensus with outlier filtering
- Low-latency architecture (<500ms updates, <50ms API)
- Real-time streaming via WebSocket
- REST APIs for price queries and historical data
- Fault-tolerant system with circuit breakers
- Redis caching + PostgreSQL persistence

---

## 🏗️ Architecture

### 🔹 Simplified View

```
Pyth ─┐
      ├── Aggregator ───> Redis ───> API ───> Client
Switchboard ─┘            ↓
                      PostgreSQL
```

### 🔹 Detailed Architecture

👉 See full diagram: `docs/architecture.md`

---

## 📸 Demo Preview

### Dashboard
![Dashboard](docs/images/dashboard.png)

### API Response
![API](docs/images/api.png)

---

## 📁 Project Structure

```
oracle-price-feed-system/
├── oracle_program/
├── backend/
│   ├── aggregator/
│   ├── oracle_service/
│   └── api/
├── database/
├── docs/
├── scripts/
├── frontend/
├── docker-compose.yml
├── README.md
```

---

## ⚙️ Tech Stack

- Rust — backend & aggregation engine  
- Anchor — Solana smart contracts  
- Node.js — API layer  
- PostgreSQL — storage  
- Redis — caching  
- WebSocket + REST APIs  
- Docker — infrastructure  

---

## ⚡ Quick Start

### 1. Start Infrastructure

```bash
docker compose up -d
```

---

### 2. Start Backend

```bash
cd backend/oracle_service
```

```powershell
$env:ORACLE_CONFIG_PATH="$PWD\oracle_service.toml"
```

```bash
cargo run
```

---

### 🌐 Server

```
http://127.0.0.1:8080
```

---

## 📊 API Usage

```bash
curl http://127.0.0.1:8080/oracle/price/BTC
curl http://127.0.0.1:8080/oracle/prices
curl http://127.0.0.1:8080/oracle/history/BTC
```

---

### 🔌 WebSocket

```
ws://127.0.0.1:8080/oracle/ws
```

Events:
- price_update  
- health_alert  
- confidence_change  
- large_price_move  

---

## 📈 Performance Targets

| Metric                  | Target        |
|------------------------|--------------|
| Price Update Latency   | < 500ms      |
| API Response Time      | < 50ms       |
| WebSocket Latency      | < 100ms      |
| Throughput             | 10k+ req/sec |

---

## 🔒 Security

- Multi-source oracle validation  
- Median-based aggregation  
- Outlier rejection  
- Staleness checks  
- Confidence validation  

---

## ⚙️ Reliability

- Graceful degradation (handles oracle failures)  
- Circuit breaker mechanism  
- Redis caching for fast reads  
- PostgreSQL persistence  

---

## 🔧 Configuration

### Supported Symbols
- BTC
- ETH

### Oracle Sources
- Pyth Network
- Switchboard

### Config File

```
backend/oracle_service/oracle_service.toml
```

---

## 🔐 Environment Variables

```
DATABASE_URL=postgres://user:password@localhost:5432/oracle
REDIS_URL=redis://127.0.0.1:6379
ORACLE_CONFIG_PATH=backend/oracle_service/oracle_service.toml
```

---

## 🧪 Testing

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_integration_tests.ps1
```

---

## 📊 Benchmarking

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\benchmark_oracle_api.ps1 `
  -BaseUrl "http://127.0.0.1:8080" `
  -Requests 500
```

---

## 🗄️ Database

```
database/001_init_oracle_tables.sql
database/002_backfill_compat_views.sql
```

---

## 🔍 Monitoring

```
GET /oracle/health
```

Tracks:
- Oracle availability  
- Aggregation status  
- API health  

---

## 📊 Demo

👉 Full walkthrough: `docs/DEMO.md`

---

## 📦 Deployment

```bash
cargo build --release
docker compose up -d
docker compose logs -f
```

---

## 💡 Why This Project?

Oracle systems are critical in DeFi. Poor design can lead to:

- Price manipulation  
- Liquidation cascades  
- Loss of funds  

This project demonstrates a robust approach using:

- Multi-source aggregation  
- Strong validation  
- Fault-tolerant design  