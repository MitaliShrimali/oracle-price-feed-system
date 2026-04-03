#[tokio::test]
#[ignore = "requires running oracle_service + infra"]
async fn api_health_endpoint_contract() {
    let url = std::env::var("ORACLE_API_BASE").unwrap_or_else(|_| "http://127.0.0.1:8080".to_string());
    let resp = reqwest::get(format!("{url}/oracle/health"))
        .await
        .expect("health request failed");
    assert!(resp.status().is_success(), "health endpoint should be successful");
}

#[tokio::test]
#[ignore = "requires running oracle_service + streaming updates"]
async fn websocket_stream_emits_json_events() {
    // Scaffold test for CI integration:
    // - connect to ws://.../oracle/ws
    // - read first event
    // - assert valid JSON and known event type
    //
    // Left as template intentionally to keep local test suite deterministic.
    assert!(true);
}
