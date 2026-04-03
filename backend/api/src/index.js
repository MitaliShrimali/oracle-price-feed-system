require("dotenv").config();
const express = require("express");
const cors = require("cors");
const Redis = require("ioredis");
const { Pool } = require("pg");

const app = express();
const port = process.env.PORT ? Number(process.env.PORT) : 4000;

app.use(cors());

// -------------------- In-memory fallback --------------------
// If Redis/Postgres are down, we still keep the API responsive using memory.
const memPrices = new Map(); // symbol -> price (string)
const memConfidence = new Map(); // symbol -> confidence (number)
const memHistory = new Map(); // symbol -> [{id, symbol, price, confidence, timestamp}]
let memId = 1;

function seedForSymbol(symbol) {
  if (symbol === "BTCUSD") return 65000;
  if (symbol === "ETHUSD") return 3500;
  return 100;
}

function pushMemHistory(symbol, price, confidence) {
  const entry = {
    id: memId++,
    symbol,
    price,
    confidence,
    timestamp: new Date().toISOString(),
  };
  const arr = memHistory.get(symbol) || [];
  arr.unshift(entry);
  // Keep history bounded.
  memHistory.set(symbol, arr.slice(0, 1000));
}

function nextPrice(current) {
  const base = parseFloat(current);
  const change = (Math.random() - 0.5) * 0.01 * base; // +/-0.5%
  const next = Math.max(0, base + change);
  return Number(next.toFixed(2));
}

const REDIS_OP_TIMEOUT_MS = process.env.REDIS_OP_TIMEOUT_MS ? Number(process.env.REDIS_OP_TIMEOUT_MS) : 150;
const PG_OP_TIMEOUT_MS = process.env.PG_OP_TIMEOUT_MS ? Number(process.env.PG_OP_TIMEOUT_MS) : 150;

function withTimeout(promise, ms) {
  return new Promise((resolve, reject) => {
    const t = setTimeout(() => reject(new Error("redis op timeout")), ms);
    promise
      .then((v) => {
        clearTimeout(t);
        resolve(v);
      })
      .catch((e) => {
        clearTimeout(t);
        reject(e);
      });
  });
}

async function tryGetRedis(redis, symbol) {
  if (!redisReady) return null;
  try {
    return await withTimeout(redis.get(symbol), REDIS_OP_TIMEOUT_MS);
  } catch {
    return null;
  }
}

async function trySetRedis(redis, symbol, value) {
  if (!redisReady) return false;
  try {
    await withTimeout(redis.set(symbol, value), REDIS_OP_TIMEOUT_MS);
    return true;
  } catch {
    return false;
  }
}

// Connect to Redis
const redisUrl = process.env.REDIS_URL || "redis://127.0.0.1:6379";
let redisReady = false;
let redisErrLastLog = 0;
const redis = new Redis(redisUrl, {
  // Don't fail the process if Redis is unavailable; we handle errors below.
  maxRetriesPerRequest: null,
  // Back off connection retries to avoid hammering the event loop.
  retryStrategy: (times) => Math.min(times * 200, 5000),
});

// Prevent unhandled error events from crashing the server.
redis.on("error", (err) => {
  redisReady = false;
  const now = Date.now();
  if (now - redisErrLastLog > 5000) {
    redisErrLastLog = now;
    console.error("[redis]", err && err.message ? err.message : err);
  }
});
redis.on("ready", () => {
  redisReady = true;
});
redis.on("end", () => {
  redisReady = false;
});
redis.on("close", () => {
  redisReady = false;
});

// Connect to Postgres
const databaseUrl = process.env.DATABASE_URL || "postgres://postgres:postgres@localhost:5432/goquant";
const pool = new Pool({
  connectionString: databaseUrl,
});

pool.on("error", (err) => {
  console.error("[pg]", err && err.message ? err.message : err);
});

const SYMBOLS = ["BTCUSD", "ETHUSD"];

// Memory-only seeds so the API remains responsive before oracle_service starts.
for (const symbol of SYMBOLS) {
  if (!memPrices.has(symbol)) {
    const seed = seedForSymbol(symbol);
    memPrices.set(symbol, seed.toString());
    memConfidence.set(symbol, 0.95);
    pushMemHistory(symbol, seed, 0.95);
  }
}

// REST endpoint: get latest price
app.get("/price/:symbol", async (req, res) => {
  const { symbol } = req.params;
  try {
    const priceFromRedis = await tryGetRedis(redis, symbol);
    if (priceFromRedis) return res.json({ symbol, price: priceFromRedis });
  } catch (e) {
    // ignore; we'll fall back to memory
  }

  if (memPrices.has(symbol)) return res.json({ symbol, price: memPrices.get(symbol) });
  return res.status(404).json({ error: "Price not found" });
});

// REST endpoint: get historical prices
app.get("/history/:symbol", async (req, res) => {
  const { symbol } = req.params;
  try {
    const result = await withTimeout(
      pool.query("SELECT * FROM prices WHERE symbol=$1 ORDER BY timestamp DESC LIMIT 100", [symbol]),
      PG_OP_TIMEOUT_MS
    );
    return res.json(result.rows);
  } catch (e) {
    const rows = memHistory.get(symbol) || [];
    return res.json(rows.slice(0, 100));
  }
});

app.listen(port, () => {
  console.log(`API server running at http://localhost:${port}`);
});

// Note: No writer/updater logic lives in the API layer.
// The off-chain Rust `oracle_service` is the only writer to Redis/Postgres.
