//! Mirror server: axum app with WS routes + HTTP POST /send.
//!
//! Routes:
//!   GET  /ui | /channel — UI clients (renderers); receive accrete frames
//!   GET  /cli           — CLI/peer clients; send frames, receive UI replies
//!   POST /send          — batch: body is YAML; converted and broadcast to all
//!                         peers. No dedicated client needed — curl works.
//!
//! The mirror does not parse accrete/content for routing; POST /send is the one
//! place that converts (YAML → the action list), and what it puts on the
//! socket is that frame's action list — the renderer decodes nothing else
//! (ADR 0021 decision 6). Each UI peer gets that action list in its own codec:
//! `acc` (binary, ADR 0080) unless the socket says `?codec=json`; CLI peers
//! default to JSON text because the console prints it. The renderer decodes
//! using the codec fixed for its connection (ADR 0084), so the send path must
//! encode per peer rather than broadcast one raw text form.

use axum::extract::ws::Message;
use axum::extract::ws::{WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use content::codec::{ActiveCodec, CodecType};
use futures::{SinkExt, StreamExt};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};

/// One connected peer: the codec its downlink frames are encoded in, and its queue.
struct Peer {
    codec: ActiveCodec,
    tx: mpsc::UnboundedSender<Message>,
}
type Peers = Arc<Mutex<Vec<Peer>>>;
type Frame = Vec<content::Content<accrete::Accrete>>;

#[derive(Clone)]
struct Ctx {
    ui: Peers,
    cli: Peers,
    /// Test frames loaded in order before live traffic, delivered to each connecting UI peer.
    initial: Arc<Vec<Frame>>,
}

pub async fn serve(
    port: u16,
    trunk_port: u16,
    dist: std::path::PathBuf,
    initial: Vec<Frame>,
) -> anyhow::Result<()> {
    let ctx = Ctx {
        ui: Arc::new(Mutex::new(Vec::new())),
        cli: Arc::new(Mutex::new(Vec::new())),
        initial: Arc::new(initial),
    };
    // startup probe (sticky): trunk up -> reverse-proxy the UI, else serve dist
    let taddr = std::net::SocketAddr::from(([127, 0, 0, 1], trunk_port));
    let proxy = crate::ui::port_up(taddr).await.then_some(taddr);
    let ui = crate::ui::UiState {
        proxy,
        dist: Arc::new(dist.clone()),
    };
    let app = Router::new()
        .route("/ui", get(ws_ui))
        .route("/channel", get(ws_ui)) // UI's host session transport path
        .route("/cli", get(ws_cli))
        .route("/send", post(http_send))
        .fallback(get(crate::ui::ui_fallback))
        .layer(axum::Extension(ui.clone()))
        .with_state(ctx);

    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    println!("stage listening on 0.0.0.0:{port}");
    println!("  ws   /channel (ui)  /cli (peers)");
    println!("  http POST /send    (body: YAML)");
    match ui.proxy {
        Some(t) => println!("  http *          -> proxy to trunk at {t}"),
        None => println!(
            "  http *          -> static {} (trunk port {trunk_port} down)",
            ui.dist.display()
        ),
    }
    axum::serve(listener, app).await?;
    Ok(())
}

/// The codec a peer's downlink frames are encoded in.
///
/// A UI socket defaults to `acc` (the renderer's own default, ADR 0080) and may pin `?codec=json`;
/// a CLI socket defaults to JSON text (the console prints it) and may pin `?codec=acc`. Anything
/// else in the query is refused — a silent fallback would hide a typo'd session setting.
fn pick_codec(is_ui: bool, query: Option<&str>) -> Result<ActiveCodec, String> {
    match query {
        Some(s) => s
            .parse::<CodecType>()
            .map(ActiveCodec::new)
            .map_err(|_| format!("codec must be `json` or `acc`, got {s:?}")),
        None => Ok(ActiveCodec::new(if is_ui {
            CodecType::Acc
        } else {
            CodecType::Json
        })),
    }
}

async fn ws_ui(
    ws: WebSocketUpgrade,
    State(ctx): State<Ctx>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    match pick_codec(true, q.get("codec").map(String::as_str)) {
        Ok(codec) => ws
            .on_upgrade(move |socket| run_peer(socket, ctx, true, codec))
            .into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, format!("{e}\n")).into_response(),
    }
}

async fn ws_cli(
    ws: WebSocketUpgrade,
    State(ctx): State<Ctx>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    match pick_codec(false, q.get("codec").map(String::as_str)) {
        Ok(codec) => ws
            .on_upgrade(move |socket| run_peer(socket, ctx, false, codec))
            .into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, format!("{e}\n")).into_response(),
    }
}

fn encode_frame(frame: &Frame, codec: &ActiveCodec) -> Result<Message, String> {
    match codec {
        ActiveCodec::Acc => codec
            .encode(frame)
            .map(Message::binary)
            .map_err(|e| e.to_string()),
        ActiveCodec::Json => codec
            .encode(frame)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                String::from_utf8(bytes)
                    .map(Message::text)
                    .map_err(|e| e.to_string())
            }),
    }
}

/// POST /send: body is YAML (Content item or array), converted to a
/// Message<Accrete> frame and broadcast. Returns the wire JSON so `curl -fsS`
/// output is inspectable. `?ui_only=1` skips CLI peers (console uses this so
/// its own event monitor does not echo the file it just sent).
async fn http_send(
    State(ctx): State<Ctx>,
    Query(q): Query<HashMap<String, String>>,
    body: String,
) -> impl IntoResponse {
    let frame = crate::proto::parse_yaml_to_frame(&body);
    match frame {
        Ok(frame) => {
            // The renderer only takes an action list (ADR 0021 decision 6) — this is that one,
            // encoded per peer in that peer's codec (ADR 0080).
            let ui_only = q.get("ui_only").is_some_and(|v| v == "1" || v == "true");
            let mut sent = 0;
            {
                let mut ui = ctx.ui.lock().await;
                for p in ui.iter_mut() {
                    let msg = match encode_frame(&frame, &p.codec) {
                        Ok(msg) => msg,
                        Err(e) => {
                            return (
                                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                                format!("error: {e}\n"),
                            )
                                .into_response();
                        }
                    };
                    if p.tx.send(msg).is_ok() {
                        sent += 1;
                    }
                }
            }
            if !ui_only {
                let mut cli = ctx.cli.lock().await;
                for p in cli.iter_mut() {
                    let msg = match encode_frame(&frame, &p.codec) {
                        Ok(msg) => msg,
                        Err(e) => {
                            return (
                                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                                format!("error: {e}\n"),
                            )
                                .into_response();
                        }
                    };
                    if p.tx.send(msg).is_ok() {
                        sent += 1;
                    }
                }
            }
            format!("ok, delivered to {sent} peer(s)\n").into_response()
        }
        Err(e) => (axum::http::StatusCode::BAD_REQUEST, format!("error: {e}\n")).into_response(),
    }
}

async fn run_peer(socket: WebSocket, ctx: Ctx, is_ui: bool, codec: ActiveCodec) {
    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
    let tx_for_cleanup = tx.clone();
    let tx_for_broadcast = tx.clone();
    if is_ui {
        for frame in ctx.initial.iter() {
            if let Ok(msg) = encode_frame(frame, &codec) {
                let _ = tx.send(msg);
            }
        }
    }
    {
        let list = if is_ui { &ctx.ui } else { &ctx.cli };
        list.lock().await.push(Peer { codec, tx });
    }

    let (mut sink, mut stream) = socket.split();

    let out = async move {
        while let Some(msg) = rx.recv().await {
            if sink.send(msg).await.is_err() {
                break;
            }
        }
    };

    let ui_b = ctx.ui.clone();
    let cli_b = ctx.cli.clone();
    let inp = async move {
        while let Some(Ok(msg)) = stream.next().await {
            if !matches!(msg, Message::Text(_) | Message::Binary(_)) {
                continue;
            }
            let mut ui_list = ui_b.lock().await;
            let mut cli_list = cli_b.lock().await;
            let all = ui_list.iter_mut().chain(cli_list.iter_mut());
            for p in all {
                if !p.tx.same_channel(&tx_for_broadcast) {
                    let _ = p.tx.send(msg.clone());
                }
            }
        }
    };

    // Either leg ending means this peer is done: a disconnect closes `stream` (inp), a dead sink ends `out`.
    // `join!` waited for both, and `out` sat on `rx.recv()` whose sender the peer list still held — so a dead
    // peer lingered until the next broadcast failed and counted as delivered.
    tokio::select! {
        _ = out => {}
        _ = inp => {}
    }

    ctx.cli
        .lock()
        .await
        .retain(|p| !p.tx.same_channel(&tx_for_cleanup));
    ctx.ui
        .lock()
        .await
        .retain(|p| !p.tx.same_channel(&tx_for_cleanup));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_defaults_to_acc_and_cli_to_json() {
        assert!(matches!(pick_codec(true, None), Ok(ActiveCodec::Acc)));
        assert!(matches!(pick_codec(false, None), Ok(ActiveCodec::Json)));
    }

    #[test]
    fn the_query_pins_either_codec() {
        assert!(matches!(
            pick_codec(true, Some("json")),
            Ok(ActiveCodec::Json)
        ));
        assert!(matches!(
            pick_codec(false, Some("acc")),
            Ok(ActiveCodec::Acc)
        ));
        assert!(matches!(
            pick_codec(true, Some(" acc ")),
            Ok(ActiveCodec::Acc)
        ));
    }

    #[test]
    fn an_unknown_codec_is_refused_not_defaulted() {
        assert!(pick_codec(true, Some("cbor")).is_err());
        assert!(pick_codec(true, Some("")).is_err());
    }
}
