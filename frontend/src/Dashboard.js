import React, { useEffect, useMemo, useState } from "react";
import axios from "axios";
import "./App.css";

const API_PREFIX = "/oracle";
const SYMBOLS = ["BTCUSD", "ETHUSD"];

export default function Dashboard() {
  const [priceMap, setPriceMap] = useState({});
  const [prevPriceMap, setPrevPriceMap] = useState({});
  const [health, setHealth] = useState([]);
  const [historyMap, setHistoryMap] = useState({});
  const [alerts, setAlerts] = useState([]);
  const [events, setEvents] = useState([]);
  const [lastRefresh, setLastRefresh] = useState(null);
  const [errorMsg, setErrorMsg] = useState("");

  const healthyCount = useMemo(
    () => health.filter((item) => item.healthy).length,
    [health]
  );
  const lastPriceRef = React.useRef({});

  useEffect(() => {
    let ws;

    const fetchAll = async () => {
      try {
        const [pricesRes, healthRes] = await Promise.all([
          axios.get(`${API_PREFIX}/prices`),
          axios.get(`${API_PREFIX}/health`),
        ]);
        const nextMap = {};
        pricesRes.data.forEach((item) => {
          nextMap[item.symbol] = item;
        });
        setPrevPriceMap(lastPriceRef.current);
        lastPriceRef.current = nextMap;
        setPriceMap(nextMap);
        setHealth(healthRes.data.symbols || []);
        const alertsRes = await axios.get(`${API_PREFIX}/alerts?limit=12`);
        setAlerts(alertsRes.data || []);

        const histories = await Promise.all(
          SYMBOLS.map((symbol) =>
            axios.get(`${API_PREFIX}/history/${symbol}?limit=20`)
          )
        );
        const nextHistory = {};
        histories.forEach((resp, idx) => {
          nextHistory[SYMBOLS[idx]] = resp.data || [];
        });
        setHistoryMap(nextHistory);
        setLastRefresh(new Date().toLocaleTimeString());
        setErrorMsg("");
      } catch (err) {
        setErrorMsg(
          err?.response?.data?.error ||
            err?.message ||
            "Failed to load dashboard data"
        );
      }
    };

    const connectWs = () => {
      ws = new WebSocket("ws://127.0.0.1:8080/oracle/ws");
      ws.onmessage = (event) => {
        try {
          const payload = JSON.parse(event.data);
          setEvents((prev) => [payload, ...prev].slice(0, 12));
        } catch (_e) {
          // Ignore malformed events.
        }
      };
      ws.onclose = () => {
        setTimeout(connectWs, 2000);
      };
    };

    fetchAll();
    connectWs();
    const timer = setInterval(fetchAll, 3000);

    return () => {
      clearInterval(timer);
      if (ws) ws.close();
    };
  }, []);

  return (
    <div className="dash-root">
      <header className="dash-header">
        <div>
          <h1>Oracle Price Feed Dashboard</h1>
          <p>Perp DEX price feed monitoring and health console</p>
        </div>
        <div className="dash-meta">
          <span>Last refresh: {lastRefresh || "-"}</span>
          <span>Healthy symbols: {healthyCount}/{health.length || 0}</span>
        </div>
      </header>

      {errorMsg ? <div className="dash-error">{errorMsg}</div> : null}

      <section className="kpi-grid">
        {SYMBOLS.map((symbol) => (
          <article className="kpi-card" key={symbol}>
            <div className="kpi-title">{symbol}</div>
            <div
              className={`kpi-price ${
                Number(priceMap[symbol]?.price || 0) >
                Number(prevPriceMap[symbol] || priceMap[symbol]?.price || 0)
                  ? "price-up"
                  : Number(priceMap[symbol]?.price || 0) <
                    Number(prevPriceMap[symbol] || priceMap[symbol]?.price || 0)
                  ? "price-down"
                  : ""
              }`}
            >
              {priceMap[symbol]?.price || "No data"}
            </div>
            <div className="kpi-sub">
              Source: {priceMap[symbol]?.source || "n/a"}
            </div>
          </article>
        ))}
      </section>

      <section className="panel-grid">
        <article className="panel">
          <h2>Oracle Health</h2>
          <table>
            <thead>
              <tr>
                <th>Symbol</th>
                <th>Status</th>
                <th>Failures</th>
                <th>Last Update</th>
              </tr>
            </thead>
            <tbody>
              {health.length ? (
                health.map((item) => (
                  <tr key={item.symbol}>
                    <td>{item.symbol}</td>
                    <td>
                      <span className={item.healthy ? "tag-good" : "tag-bad"}>
                        {item.healthy ? "Healthy" : "Degraded"}
                      </span>
                    </td>
                    <td>{item.failures}/{item.max_failures}</td>
                    <td>{item.last_update_unix || "-"}</td>
                  </tr>
                ))
              ) : (
                <tr>
                  <td colSpan="4">No health data</td>
                </tr>
              )}
            </tbody>
          </table>
        </article>

        <article className="panel">
          <h2>Live WebSocket Events</h2>
          <div className="event-list">
            {events.length ? (
              events.map((e, idx) => (
                <div className="event-item" key={`${e.type || "event"}-${idx}`}>
                  <strong>{e.type || "event"}</strong>
                  <pre>{JSON.stringify(e, null, 2)}</pre>
                </div>
              ))
            ) : (
              <p>No events yet</p>
            )}
          </div>
        </article>
      </section>

      <section className="panel-grid">
        <article className="panel">
          <h2>Last Alerts (deviation_alerts)</h2>
          <table>
            <thead>
              <tr>
                <th>Time</th>
                <th>Symbol</th>
                <th>Type</th>
                <th>Deviation</th>
              </tr>
            </thead>
            <tbody>
              {alerts.length ? (
                alerts.map((alert) => (
                  <tr key={alert.id}>
                    <td>{new Date(alert.created_at).toLocaleTimeString()}</td>
                    <td>{alert.symbol}</td>
                    <td>{alert.alert_type}</td>
                    <td>{alert.deviation_bps ? `${alert.deviation_bps} bps` : "-"}</td>
                  </tr>
                ))
              ) : (
                <tr>
                  <td colSpan="4">No deviation alerts yet</td>
                </tr>
              )}
            </tbody>
          </table>
        </article>

        {SYMBOLS.map((symbol) => (
          <article className="panel" key={`${symbol}-history`}>
            <h2>{symbol} Recent History</h2>
            <table>
              <thead>
                <tr>
                  <th>Time</th>
                  <th>Price</th>
                  <th>Confidence</th>
                </tr>
              </thead>
              <tbody>
                {(historyMap[symbol] || []).length ? (
                  historyMap[symbol].map((row, idx) => (
                    <tr key={`${symbol}-${idx}`}>
                      <td>{new Date(row.timestamp).toLocaleTimeString()}</td>
                      <td>{row.price}</td>
                      <td>{row.confidence || "-"}</td>
                    </tr>
                  ))
                ) : (
                  <tr>
                    <td colSpan="3">No history rows</td>
                  </tr>
                )}
              </tbody>
            </table>
          </article>
        ))}
      </section>
    </div>
  );
}
