use crate::state::AppState;
use axum::{
    extract::{State, WebSocketUpgrade},
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use tokio::time::{interval, Duration};

pub async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(|socket| async move {
        let (mut sender, mut receiver) = socket.split();

        // Send initial snapshot immediately on connect
        match state.snapshot().await {
            Ok(snapshot) => {
                let _ = sender
                    .send(axum::extract::ws::Message::Text(
                        serde_json::to_string(&snapshot).unwrap_or_default(),
                    ))
                    .await;
            }
            Err(e) => {
                tracing::warn!("Failed to send initial snapshot: {}", e);
            }
        }

        // Periodically broadcast snapshots every 5 seconds
        let mut tick = interval(Duration::from_secs(5));
        let state_clone = state.clone();
        let sender_task = async move {
            loop {
                tick.tick().await;
                match state_clone.snapshot().await {
                    Ok(snapshot) => {
                        if let Err(e) = sender
                            .send(axum::extract::ws::Message::Text(
                                serde_json::to_string(&snapshot).unwrap_or_default(),
                            ))
                            .await
                        {
                            tracing::debug!("WebSocket send error: {}", e);
                            break;
                        }
                    }
                    Err(e) => {
                        tracing::warn!("Failed to broadcast snapshot: {}", e);
                    }
                }
            }
        };

        // Read incoming messages (for subscription control)
        let receiver_task = async move {
            while let Some(Ok(msg)) = receiver.next().await {
                if let axum::extract::ws::Message::Text(text) = msg {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                        if let Some(channel) = value.get("channel").and_then(|c| c.as_str()) {
                            if channel == "snapshot" {
                                // Client subscribed to snapshot stream; already broadcasting
                                tracing::debug!("Client subscribed to snapshot channel");
                            }
                        }
                    }
                }
            }
        };

        // Run both tasks concurrently; exit when either ends
        tokio::select! {
            _ = sender_task => {},
            _ = receiver_task => {},
        }
    })
}
