//! Interactive console attached to the running mirror.
//!
//! `stage serve` starts the WS mirror and immediately drops into this REPL on
//! the same terminal — one process, one window. The console connects to the
//! mirror as a /cli peer to monitor events, and `/send` posts the YAML to the
//! mirror's HTTP `/send` broadcast so every UI peer gets its own codec (acc),
//! rather than forwarding table-less JSON text to an acc socket.

use futures::{SinkExt, StreamExt};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use rustyline::DefaultEditor;
use tokio_tungstenite::tungstenite::Message;

async fn post_send(port: u16, body: String) -> anyhow::Result<Option<String>> {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;

    let client = Client::builder(TokioExecutor::new()).build_http();
    let req = Request::builder()
        .method("POST")
        .uri(format!("http://127.0.0.1:{port}/send?ui_only=1"))
        .body(Body::from(body))?;
    let resp = client.request(req).await?;
    let status = resp.status();
    let bytes = resp.into_body().collect().await?.to_bytes();
    if status.is_success() {
        Ok(None)
    } else {
        Ok(Some(String::from_utf8_lossy(&bytes).trim().to_string()))
    }
}

pub async fn run(port: u16) -> anyhow::Result<()> {
    let url = format!("ws://127.0.0.1:{port}/cli");
    // The mirror is spawned just before the console connects; a fixed sleep is not a promise, and a slow machine
    // was killing the whole process on the first connection refused. Retry for a short window, then give up.
    let mut attempt = 0;
    let ws = loop {
        match tokio_tungstenite::connect_async(&url).await {
            Ok((ws, _)) => break ws,
            Err(e) => {
                attempt += 1;
                if attempt >= 100 {
                    return Err(e.into());
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        }
    };
    let (mut sink, mut stream) = ws.split();

    // Background task: print everything coming back from the mirror (UI event
    // frames, peer chatter) so the console doubles as an event monitor.
    // Echo as YAML rather than one-line JSON (user ruling 2026-10-02): a newline after `<-`, and
    // structured indentation — the event stream is meant for humans, the same shape as the /send payload.
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    tokio::spawn(async move {
        while let Some(Ok(msg)) = stream.next().await {
            // The UI sends acc by default: decode the Binary frame back to JSON before printing, otherwise the event stream
            // vanishes silently under the default config (auto-detect on the first byte, no codec pinning needed).
            let text = match &msg {
                Message::Text(t) => serde_json::from_str::<serde_json::Value>(t)
                    .ok()
                    .and_then(|v| serde_yaml::to_string(&v).ok())
                    // Text frames that are not JSON are shown as they are
                    .or_else(|| Some(t.to_string())),
                Message::Binary(b) => content::codec::ActiveCodec::Acc
                    .decode::<content::Outflow>(b)
                    .ok()
                    .and_then(|o| serde_json::to_value(&o).ok())
                    .or_else(|| {
                        content::codec::ActiveCodec::Acc
                            .decode::<Vec<content::Content<accrete::Accrete>>>(b)
                            .ok()
                            .and_then(|f| serde_json::to_value(&f).ok())
                    })
                    .and_then(|v| serde_yaml::to_string(&v).ok()),
                _ => None,
            };
            if let Some(t) = text {
                if tx.send(t).is_err() {
                    break;
                }
            }
        }
    });
    let printer = tokio::spawn(async move {
        while let Some(t) = rx.recv().await {
            println!("<-\n{}", t.trim_end());
        }
    });

    let rl = std::sync::Arc::new(tokio::sync::Mutex::new(DefaultEditor::new()?));
    println!("console — /send <file.yaml> /raw <text> /quit; UI replies stream below");
    loop {
        // readline blocks; spawn_blocking keeps the async runtime free.
        let rl = rl.clone();
        let line = {
            tokio::task::spawn_blocking(move || {
                let mut guard = rl.blocking_lock();
                match guard.readline("stage> ") {
                    Ok(l) => {
                        let _ = guard.add_history_entry(l.trim());
                        Ok(l)
                    }
                    Err(rustyline::error::ReadlineError::Interrupted)
                    | Err(rustyline::error::ReadlineError::Eof) => Err(()),
                    Err(e) => {
                        eprintln!("readline error: {e}");
                        Err(())
                    }
                }
            })
            .await
            .map_err(|e| anyhow::anyhow!("join error: {e}"))?
        };
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(file) = line.strip_prefix("/send ") {
            let file = file.trim();
            match std::fs::read_to_string(file) {
                Ok(src) => match post_send(port, src).await {
                    Err(e) => println!("! {e}"),
                    Ok(Some(err)) => println!("! {err}"),
                    Ok(None) => {}
                },
                Err(e) => println!("! {e}"),
            }
            continue;
        } else if let Some(raw) = line.strip_prefix("/raw ") {
            let text = raw.to_string();
            sink.send(Message::Text(text.into())).await?;
            continue;
        } else if line == "/quit" || line == "/q" {
            break;
        } else {
            println!("! unknown command (try /send <file>, /raw <text>, /quit)");
            continue;
        };
    }
    printer.abort();
    Ok(())
}
