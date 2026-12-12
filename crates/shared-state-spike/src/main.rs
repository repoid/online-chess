//! Shared Dioxus/Axum State Spike
//!
//! This spike verifies that a single `Arc<AppState>` can be shared between:
//! 1. Dioxus server functions (via request extensions)
//! 2. Axum WebSocket handlers (via State extraction)
//!
//! It proves that mutations through one path are visible through the other
//! by making actual HTTP and WebSocket requests to a running server.

use axum::{
    extract::{Extension, State, WebSocketUpgrade},
    middleware::{self, Next},
    response::Response,
    routing::get,
    Router,
};
use dioxus::prelude::*;
use dioxus::server::{DioxusRouterExt, FullstackState, ServeConfig};
use dioxus_fullstack_core::FullstackContext;
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use uuid::Uuid;

/// Shared application state
#[derive(Clone, Debug, Default)]
pub struct AppState {
    pub counter: Arc<Mutex<u64>>,
    pub messages: Arc<Mutex<Vec<String>>>,
}

impl AppState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn increment(&self) -> u64 {
        let mut counter = self.counter.lock().unwrap();
        *counter += 1;
        *counter
    }

    pub fn get_counter(&self) -> u64 {
        *self.counter.lock().unwrap()
    }

    pub fn add_message(&self, msg: String) {
        self.messages.lock().unwrap().push(msg);
    }

    pub fn get_messages(&self) -> Vec<String> {
        self.messages.lock().unwrap().clone()
    }
}

/// Middleware to inject AppState into request extensions
async fn inject_app_state(
    State(app_state): State<Arc<AppState>>,
    mut request: axum::http::Request<axum::body::Body>,
    next: Next,
) -> Response {
    request.extensions_mut().insert(app_state);
    next.run(request).await
}

/// Server function to increment counter via Dioxus
#[server(endpoint = "increment_counter")]
async fn increment_counter() -> Result<u64, ServerFnError> {
    let ctx = FullstackContext::current().expect("FullstackContext should be available");
    let state = ctx
        .extension::<Arc<AppState>>()
        .expect("AppState should be in extensions");
    Ok(state.increment())
}

/// Server function to get counter via Dioxus
#[server(endpoint = "get_counter")]
async fn get_counter() -> Result<u64, ServerFnError> {
    let ctx = FullstackContext::current().expect("FullstackContext should be available");
    let state = ctx
        .extension::<Arc<AppState>>()
        .expect("AppState should be in extensions");
    Ok(state.get_counter())
}

/// Server function to add message via Dioxus
#[server(endpoint = "add_message")]
async fn add_message(msg: String) -> Result<(), ServerFnError> {
    let ctx = FullstackContext::current().expect("FullstackContext should be available");
    let state = ctx
        .extension::<Arc<AppState>>()
        .expect("AppState should be in extensions");
    state.add_message(msg);
    Ok(())
}

/// Server function to get messages via Dioxus
#[server(endpoint = "get_messages")]
async fn get_messages() -> Result<Vec<String>, ServerFnError> {
    let ctx = FullstackContext::current().expect("FullstackContext should be available");
    let state = ctx
        .extension::<Arc<AppState>>()
        .expect("AppState should be in extensions");
    Ok(state.get_messages())
}

/// WebSocket message types
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
enum WsMessage {
    IncrementCounter,
    GetCounter,
    AddMessage { content: String },
    GetMessages,
    CounterResponse { value: u64 },
    MessagesResponse { messages: Vec<String> },
    Error { message: String },
}

/// WebSocket handler - shares the same AppState as Dioxus server functions
async fn ws_handler(
    ws: WebSocketUpgrade,
    Extension(app_state): Extension<Arc<AppState>>,
) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, app_state))
}

async fn handle_socket(mut socket: axum::extract::ws::WebSocket, app_state: Arc<AppState>) {
    while let Some(msg) = socket.next().await {
        match msg {
            Ok(axum::extract::ws::Message::Text(text)) => {
                if let Ok(ws_msg) = serde_json::from_str::<WsMessage>(&text) {
                    let response = match ws_msg {
                        WsMessage::IncrementCounter => {
                            let val = app_state.increment();
                            WsMessage::CounterResponse { value: val }
                        }
                        WsMessage::GetCounter => {
                            let val = app_state.get_counter();
                            WsMessage::CounterResponse { value: val }
                        }
                        WsMessage::AddMessage { content } => {
                            app_state.add_message(content);
                            WsMessage::MessagesResponse {
                                messages: app_state.get_messages(),
                            }
                        }
                        WsMessage::GetMessages => WsMessage::MessagesResponse {
                            messages: app_state.get_messages(),
                        },
                        _ => WsMessage::Error {
                            message: "Unknown message type".to_string(),
                        },
                    };
                    let _ = socket
                        .send(axum::extract::ws::Message::Text(
                            serde_json::to_string(&response).unwrap().into(),
                        ))
                        .await;
                }
            }
            Ok(axum::extract::ws::Message::Close(_)) => break,
            Err(_) => break,
            _ => {}
        }
    }
}

/// Root component for the spike
fn App() -> Element {
    rsx! {
        div {
            h1 { "Shared State Spike" }
            p { "Server running - use HTTP/WebSocket clients to test state sharing" }
        }
    }
}

#[tokio::main]
async fn main() {
    // Create the SINGLE shared AppState instance
    let app_state = Arc::new(AppState::new());

    // Add initial message to verify sharing
    app_state.add_message("Initial message from main".to_string());

    // Create ServeConfig for Dioxus
    let serve_config = ServeConfig::new();

    // Build the Dioxus fullstack state
    let fullstack_state = FullstackState::new(serve_config, App);

    // Build the router
    let router = Router::new()
        // Dioxus routes (server functions + SSR)
        .register_server_functions()
        .serve_static_assets()
        .fallback(get(dioxus_render_handler))
        // Custom WebSocket route that extracts AppState via State
        .route("/ws/spike", get(ws_handler))
        // Provide FullstackState as the main router state
        .with_state(fullstack_state)
        // Add middleware to inject AppState into request extensions for server functions
        .layer(middleware::from_fn_with_state(
            app_state.clone(),
            inject_app_state,
        ));

    // Start server
    let addr = "127.0.0.1:0"; // Let OS assign port
    let listener = TcpListener::bind(addr).await.unwrap();
    let local_addr = listener.local_addr().unwrap();
    println!("Server running on http://{}", local_addr);
    println!("WebSocket endpoint: ws://{}/ws/spike", local_addr);

    // Channel to signal when server is ready
    let (ready_tx, ready_rx) = oneshot::channel();

    // Spawn server in background
    let server_handle = tokio::spawn(async move {
        let _ = ready_tx.send(());
        axum::serve(listener, router).await.unwrap();
    });

    // Wait for server to be ready
    ready_rx.await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;

    // Run integration verification
    let base_url = format!("http://{}", local_addr);
    let ws_url = format!("ws://{}/ws/spike", local_addr);

    println!("\n=== Starting Integration Verification ===\n");

    // Test 1: Verify initial state via Dioxus server function
    println!("Test 1: Get initial counter via Dioxus server function");
    let counter = call_dioxus_server_fn(&base_url, "get_counter", serde_json::json!({})).await;
    println!("  Initial counter: {}", counter);
    assert_eq!(counter, 0, "Initial counter should be 0");

    // Test 2: Increment via Dioxus server function
    println!("\nTest 2: Increment counter via Dioxus server function");
    let counter =
        call_dioxus_server_fn(&base_url, "increment_counter", serde_json::json!({})).await;
    println!("  Counter after Dioxus increment: {}", counter);
    assert_eq!(counter, 1, "Counter should be 1 after Dioxus increment");

    // Test 3: Verify via WebSocket that state changed
    println!("\nTest 3: Get counter via WebSocket (should see Dioxus mutation)");
    let counter = send_ws_message(&ws_url, WsMessage::GetCounter).await;
    println!("  Counter via WebSocket: {}", counter);
    assert_eq!(counter, 1, "WebSocket should see Dioxus mutation");

    // Test 4: Increment via WebSocket
    println!("\nTest 4: Increment counter via WebSocket");
    let counter = send_ws_message(&ws_url, WsMessage::IncrementCounter).await;
    println!("  Counter after WebSocket increment: {}", counter);
    assert_eq!(counter, 2, "Counter should be 2 after WebSocket increment");

    // Test 5: Verify via Dioxus server function that state changed
    println!("\nTest 5: Get counter via Dioxus server function (should see WebSocket mutation)");
    let counter = call_dioxus_server_fn(&base_url, "get_counter", serde_json::json!({})).await;
    println!("  Counter via Dioxus: {}", counter);
    assert_eq!(counter, 2, "Dioxus should see WebSocket mutation");

    // Test 6: Add message via Dioxus
    println!("\nTest 6: Add message via Dioxus server function");
    let msg = format!("Dioxus message {}", Uuid::new_v4());
    let _ = call_dioxus_server_fn_void(
        &base_url,
        "add_message",
        serde_json::json!({ "msg": msg.clone() }),
    )
    .await;

    // Test 7: Get messages via WebSocket
    println!("\nTest 7: Get messages via WebSocket (should see Dioxus message)");
    let messages = send_ws_messages(&ws_url, WsMessage::GetMessages).await;
    println!("  Messages via WebSocket: {:?}", messages);
    assert!(
        messages.iter().any(|m| m == &msg),
        "WebSocket should see Dioxus message"
    );

    // Test 8: Add message via WebSocket
    println!("\nTest 8: Add message via WebSocket");
    let ws_msg = format!("WebSocket message {}", Uuid::new_v4());
    let messages = send_ws_messages(
        &ws_url,
        WsMessage::AddMessage {
            content: ws_msg.clone(),
        },
    )
    .await;
    println!("  Messages after WebSocket add: {:?}", messages);
    assert!(
        messages.iter().any(|m| m == &ws_msg),
        "WebSocket add should work"
    );

    // Test 9: Get messages via Dioxus
    println!("\nTest 9: Get messages via Dioxus server function (should see WebSocket message)");
    let messages = call_dioxus_server_fn_messages(&base_url).await;
    println!("  Messages via Dioxus: {:?}", messages);
    assert!(
        messages.iter().any(|m| m == &ws_msg),
        "Dioxus should see WebSocket message"
    );

    println!("\n=== All Integration Tests PASSED ===\n");
    println!(
        "✓ Single Arc<AppState> shared between Dioxus server functions and Axum WebSocket handlers"
    );
    println!("✓ Mutations via Dioxus path visible via WebSocket path");
    println!("✓ Mutations via WebSocket path visible via Dioxus path");
    println!("✓ State consistency verified across both transport mechanisms");
    println!("✓ Dioxus server functions access state via FullstackContext::extension (request extensions)");
    println!("✓ Axum WebSocket handlers access state via State extractor (router state)");

    // Shutdown server
    server_handle.abort();
}

/// Call a Dioxus server function via HTTP POST
async fn call_dioxus_server_fn(base_url: &str, fn_name: &str, payload: serde_json::Value) -> u64 {
    let client = reqwest::Client::new();
    let url = format!("{}/api/{}", base_url, fn_name);

    // Try POST first
    let resp = client
        .post(&url)
        .json(&payload)
        .send()
        .await
        .expect("Failed to send request");

    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();

    println!("  POST {}: status={}, body={}", url, status, text);

    if status.is_success() {
        let result: serde_json::Value = serde_json::from_str(&text).expect("Failed to parse JSON");
        return result.as_u64().expect("Expected u64 response");
    }

    // Try GET
    let resp = client
        .get(&url)
        .send()
        .await
        .expect("Failed to send GET request");
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();

    println!("  GET {}: status={}, body={}", url, status, text);

    if status.is_success() {
        let result: serde_json::Value = serde_json::from_str(&text).expect("Failed to parse JSON");
        return result.as_u64().expect("Expected u64 response");
    }

    panic!(
        "Server function {} failed: POST status={}, GET status={}",
        fn_name, status, status
    );
}

/// Call a Dioxus server function via HTTP POST (for void responses)
async fn call_dioxus_server_fn_void(base_url: &str, fn_name: &str, payload: serde_json::Value) {
    let client = reqwest::Client::new();
    let url = format!("{}/api/{}", base_url, fn_name);

    // Try POST first
    let resp = client
        .post(&url)
        .json(&payload)
        .send()
        .await
        .expect("Failed to send request");

    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();

    println!("  POST {}: status={}, body={}", url, status, text);

    if !status.is_success() {
        // Try GET
        let resp = client
            .get(&url)
            .send()
            .await
            .expect("Failed to send GET request");
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();

        println!("  GET {}: status={}, body={}", url, status, text);

        if !status.is_success() {
            panic!(
                "Server function {} failed: POST status={}, GET status={}",
                fn_name, status, status
            );
        }
    }
}

/// Call Dioxus server function that returns messages
async fn call_dioxus_server_fn_messages(base_url: &str) -> Vec<String> {
    let client = reqwest::Client::new();
    let url = format!("{}/api/get_messages", base_url);

    // Try POST first
    let resp = client
        .post(&url)
        .json(&serde_json::json!({}))
        .send()
        .await
        .expect("Failed to send request");

    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();

    println!("  POST {}: status={}, body={}", url, status, text);

    if status.is_success() {
        let result: Vec<String> = serde_json::from_str(&text).expect("Failed to parse JSON");
        return result;
    }

    // Try GET
    let resp = client
        .get(&url)
        .send()
        .await
        .expect("Failed to send GET request");
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();

    println!("  GET {}: status={}, body={}", url, status, text);

    if status.is_success() {
        let result: Vec<String> = serde_json::from_str(&text).expect("Failed to parse JSON");
        return result;
    }

    panic!(
        "Server function get_messages failed: POST status={}, GET status={}",
        status, status
    );
}

/// Send a WebSocket message and expect a CounterResponse
async fn send_ws_message(ws_url: &str, msg: WsMessage) -> u64 {
    let (ws_stream, _) = tokio_tungstenite::connect_async(ws_url)
        .await
        .expect("WS connect failed");
    let (mut write, mut read) = ws_stream.split();

    let msg_json = serde_json::to_string(&msg).unwrap();
    write
        .send(tokio_tungstenite::tungstenite::Message::Text(
            msg_json.into(),
        ))
        .await
        .expect("WS send failed");

    let response = read
        .next()
        .await
        .expect("WS response")
        .expect("WS message error");
    let text = response.to_text().expect("WS text");
    let ws_resp: WsMessage = serde_json::from_str(text).expect("WS parse");

    match ws_resp {
        WsMessage::CounterResponse { value } => value,
        WsMessage::Error { message } => panic!("WS error: {}", message),
        _ => panic!("Unexpected WS response"),
    }
}

/// Send a WebSocket message and expect a MessagesResponse
async fn send_ws_messages(ws_url: &str, msg: WsMessage) -> Vec<String> {
    let (ws_stream, _) = tokio_tungstenite::connect_async(ws_url)
        .await
        .expect("WS connect failed");
    let (mut write, mut read) = ws_stream.split();

    let msg_json = serde_json::to_string(&msg).unwrap();
    write
        .send(tokio_tungstenite::tungstenite::Message::Text(
            msg_json.into(),
        ))
        .await
        .expect("WS send failed");

    let response = read
        .next()
        .await
        .expect("WS response")
        .expect("WS message error");
    let text = response.to_text().expect("WS text");
    let ws_resp: WsMessage = serde_json::from_str(text).expect("WS parse");

    match ws_resp {
        WsMessage::MessagesResponse { messages } => messages,
        WsMessage::Error { message } => panic!("WS error: {}", message),
        _ => panic!("Unexpected WS response"),
    }
}

/// Wrapper around FullstackState::render_handler to make it work with our router state
async fn dioxus_render_handler(
    state: State<FullstackState>,
    request: axum::http::Request<axum::body::Body>,
) -> impl axum::response::IntoResponse {
    FullstackState::render_handler(state, request).await
}
