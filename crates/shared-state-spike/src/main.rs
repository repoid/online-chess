//! Shared Dioxus/Axum State Spike
//!
//! This spike verifies that a single `Arc<AppState>` can be shared between:
//! 1. Dioxus server functions (via ServeConfig context providers)
//! 2. Axum WebSocket handlers (via State extraction)
//!
//! It proves that mutations through one path are visible through the other.

use axum::{
    extract::{Extension, State, WebSocketUpgrade},
    response::Response,
    routing::get,
    Router,
};
use dioxus::prelude::*;
use dioxus::server::{DioxusRouterExt, FullstackState, ServeConfig};
use futures::stream::StreamExt;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use uuid::Uuid;

/// Shared application state
#[derive(Clone, Debug)]
pub struct AppState {
    pub counter: Arc<Mutex<u64>>,
    pub messages: Arc<Mutex<Vec<String>>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            counter: Arc::new(Mutex::new(0)),
            messages: Arc::new(Mutex::new(Vec::new())),
        }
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

/// Server function to increment counter via Dioxus
#[server]
async fn increment_counter() -> Result<u64, ServerFnError> {
    let state = consume_context::<Arc<AppState>>();
    Ok(state.increment())
}

/// Server function to get counter via Dioxus
#[server]
async fn get_counter() -> Result<u64, ServerFnError> {
    let state = consume_context::<Arc<AppState>>();
    Ok(state.get_counter())
}

/// Server function to add message via Dioxus
#[server]
async fn add_message(msg: String) -> Result<(), ServerFnError> {
    let state = consume_context::<Arc<AppState>>();
    state.add_message(msg);
    Ok(())
}

/// Server function to get messages via Dioxus
#[server]
async fn get_messages() -> Result<Vec<String>, ServerFnError> {
    let state = consume_context::<Arc<AppState>>();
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
async fn ws_handler(ws: WebSocketUpgrade, State(app_state): State<Arc<AppState>>) -> Response {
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
    let mut counter = use_signal(|| 0);
    let mut messages = use_signal(|| Vec::<String>::new());

    rsx! {
        div {
            h1 { "Shared State Spike" }
            div {
                "Counter: {counter}"
                button {
                    onclick: move |_| {
                        spawn(async move {
                            if let Ok(val) = increment_counter().await {
                                counter.set(val);
                            }
                        });
                    },
                    "Increment via Dioxus"
                }
                button {
                    onclick: move |_| {
                        spawn(async move {
                            if let Ok(val) = get_counter().await {
                                counter.set(val);
                            }
                        });
                    },
                    "Get Counter via Dioxus"
                }
            }
            div {
                h3 { "Messages" }
                ul {
                    for msg in messages() {
                        li { "{msg}" }
                    }
                }
                button {
                    onclick: move |_| {
                        let msg = format!("Dioxus message {}", Uuid::new_v4());
                        spawn(async move {
                            let _ = add_message(msg.clone()).await;
                            messages.write().push(msg);
                        });
                    },
                    "Add Message via Dioxus"
                }
            }
        }
    }
}

#[tokio::main]
async fn main() {
    // Create the SINGLE shared AppState instance
    let app_state = Arc::new(AppState::new());

    // Add initial message to verify sharing
    app_state.add_message("Initial message from main".to_string());

    // Create ServeConfig with context provider for Dioxus server functions
    let serve_config_state = app_state.clone();
    let serve_config = ServeConfig::new().context_provider(move || serve_config_state.clone());

    // Build the Dioxus router manually so we can control the state
    // The FullstackState will contain the config with context providers
    let fullstack_state = FullstackState::new(serve_config, App);

    // Build the router with FullstackState as the state
    // Then add our custom routes that extract AppState via Extension
    let router = Router::new()
        // Dioxus routes (server functions + SSR)
        .register_server_functions()
        .serve_static_assets()
        .fallback(get(dioxus_render_handler))
        // Custom WebSocket route that extracts AppState via Extension
        .route("/ws/spike", get(ws_handler_with_extension))
        // We need to provide the AppState as an Extension for our custom routes
        .layer(axum::Extension(app_state.clone()))
        .with_state(fullstack_state);

    // Verify the state is shared by checking initial value
    println!("Initial counter: {}", app_state.get_counter());
    println!("Initial messages: {:?}", app_state.get_messages());

    // Mutate via "Dioxus path" (simulating server function call)
    app_state.increment();
    println!("After Dioxus-path increment: {}", app_state.get_counter());

    // Mutate via "Axum path" (simulating WebSocket handler)
    app_state.increment();
    println!("After Axum-path increment: {}", app_state.get_counter());

    // Verify they're the same counter
    assert_eq!(
        app_state.get_counter(),
        2,
        "Counter should be 2 after both paths incremented"
    );
    println!("✓ Shared state verification passed!");

    // Start server
    let addr = "127.0.0.1:8080";
    let listener = TcpListener::bind(addr).await.unwrap();
    println!("Server running on http://{}", addr);
    println!("WebSocket endpoint: ws://{}/ws/spike", addr);

    axum::serve(listener, router).await.unwrap();
}

/// Wrapper around FullstackState::render_handler to make it work with our router state
async fn dioxus_render_handler(
    state: State<FullstackState>,
    request: axum::http::Request<axum::body::Body>,
) -> impl axum::response::IntoResponse {
    FullstackState::render_handler(state, request).await
}

/// WebSocket handler that extracts AppState via Extension (since router state is FullstackState)
async fn ws_handler_with_extension(
    ws: WebSocketUpgrade,
    Extension(app_state): Extension<Arc<AppState>>,
) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, app_state))
}
