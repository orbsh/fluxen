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
//! (ADR 0021 decision 6).

use axum::extract::ws::Message;
use axum::extract::ws::{WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::Router;
use futures::{SinkExt, StreamExt};
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};

type Peer = mpsc::UnboundedSender<Message>;
type Peers = Arc<Mutex<Vec<Peer>>>;

#[derive(Clone)]
struct Ctx {
    ui: Peers,
    cli: Peers,
}

pub async fn serve(port: u16, trunk_port: u16, dist: std::path::PathBuf) -> anyhow::Result<()> {
    let ctx = Ctx {
        ui: Arc::new(Mutex::new(Vec::new())),
        cli: Arc::new(Mutex::new(Vec::new())),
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
        .route("/channel", get(ws_ui)) // UI's WsTransport path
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

async fn ws_ui(ws: WebSocketUpgrade, State(ctx): State<Ctx>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| run_peer(socket, ctx, true))
}

async fn ws_cli(ws: WebSocketUpgrade, State(ctx): State<Ctx>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| run_peer(socket, ctx, false))
}

/// POST /send: body is YAML (Content item or array), converted to a
/// Message<Accrete> frame and broadcast. Returns the wire JSON so `curl -fsS`
/// output is inspectable.
async fn http_send(State(ctx): State<Ctx>, body: String) -> impl IntoResponse {
    let frame = crate::proto::parse_yaml_to_frame(&body);
    match frame {
        Ok(frame) => {
            // The renderer only takes an action list (ADR 0021 decision 6) — this is that one.
            let text = match serde_json::to_string(&frame) {
                Ok(t) => t,
                Err(e) => {
                    return (
                        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                        format!("error: {e}\n"),
                    )
                        .into_response();
                }
            };
            let mut ui = ctx.ui.lock().await;
            let mut cli = ctx.cli.lock().await;
            let all = ui.iter_mut().chain(cli.iter_mut());
            let mut sent = 0;
            for p in all {
                if p.send(Message::text(text.clone())).is_ok() {
                    sent += 1;
                }
            }
            format!("ok, delivered to {sent} peer(s)\n").into_response()
        }
        Err(e) => (axum::http::StatusCode::BAD_REQUEST, format!("error: {e}\n")).into_response(),
    }
}

/// If this is the transport's `__ping__`, the `__pong__` to send back — in the encoding it arrived in, so
/// a JSON page stays text and a CBOR page stays binary.
fn answer_probe(msg: &Message) -> Option<Message> {
    let pong = content::Outflow {
        dest: content::PONG_DEST.to_owned(),
        id: None,
        data: serde_json::Value::Null,
    };
    match msg {
        Message::Text(text) => {
            let out: content::Outflow = serde_json::from_str(text).ok()?;
            if out.dest != content::PING_DEST {
                return None;
            }
            serde_json::to_string(&pong).ok().map(Message::text)
        }
        Message::Binary(bytes) => {
            let cbor = content::codec::ActiveCodec::Cbor;
            let out: content::Outflow = cbor.decode(bytes.as_ref()).ok()?;
            if out.dest != content::PING_DEST {
                return None;
            }
            cbor.encode(&pong).ok().map(Message::binary)
        }
        _ => None,
    }
}

async fn run_peer(socket: WebSocket, ctx: Ctx, is_ui: bool) {
    let (tx, mut rx) = mpsc::unbounded_channel::<Message>();
    let tx_for_cleanup = tx.clone();
    let tx_for_broadcast = tx.clone();
    {
        let list = if is_ui { &ctx.ui } else { &ctx.cli };
        list.lock().await.push(tx);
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
            // The transport's own frames (ADR 0044): answer a probe, and never relay it to other peers —
            // a heartbeat is between this socket and this server, not page traffic.
            if let Some(pong) = answer_probe(&msg) {
                let _ = tx_for_broadcast.send(pong);
                continue;
            }
            let mut ui_list = ui_b.lock().await;
            let mut cli_list = cli_b.lock().await;
            let all = ui_list.iter_mut().chain(cli_list.iter_mut());
            for p in all {
                if !p.same_channel(&tx_for_broadcast) {
                    let _ = p.send(msg.clone());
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
        .retain(|p| !p.same_channel(&tx_for_cleanup));
    ctx.ui
        .lock()
        .await
        .retain(|p| !p.same_channel(&tx_for_cleanup));
}
