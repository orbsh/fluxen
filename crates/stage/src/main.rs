mod console;
mod mirror;
mod ui;

use clap::{Parser, Subcommand};
use stage::proto;

/// The serve defaults, declared once: clap's `default_value` and the no-subcommand fallback both read these, so
/// they cannot drift.
const DEFAULT_PORT: u16 = 3002;
const DEFAULT_TRUNK: u16 = 8281;
const DEFAULT_DIST: &str = "crates/ui_leptos/dist";

#[derive(Parser)]
#[command(
    name = "stage",
    about = "Accrete dev gateway: mirror + console + YAML send"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Start the mirror and drop into the interactive console
    Serve {
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        /// trunk dev-server port; up -> reverse-proxy the UI from it
        #[arg(long, default_value_t = DEFAULT_TRUNK)]
        trunk: u16,
        /// dist dir served when trunk is down (relative to cwd)
        #[arg(long, default_value = DEFAULT_DIST)]
        dist: String,
        /// test YAML files loaded in order for each connecting UI peer
        #[arg(value_name = "FILES")]
        files: Vec<String>,
    },
    /// Offline: parse a YAML frame file and print the wire JSON — the action list
    /// itself; stage has no envelope to print
    Tojson { file: String },
    /// Offline: parse a YAML frame file and print its `acc` binary frame as lowercase hex
    Toacc { file: String },
    /// Print the JSON Schema (draft 2020-12) of the Accrete wire shape
    Schema,
    /// Print the `acc` wire vocabulary: enum variant ids, field order and optional bits (ADR 0080)
    Vocab,
    /// Offline: decode an `acc` binary frame file (a layout frame or an uplink outflow) to JSON
    Decode { file: String },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let default_serve = || Cmd::Serve {
        port: DEFAULT_PORT,
        trunk: DEFAULT_TRUNK,
        dist: DEFAULT_DIST.into(),
        files: Vec::new(),
    };
    match cli.cmd.unwrap_or_else(default_serve) {
        Cmd::Serve { port, trunk, dist, files } => {
            // Parse the optional test frames before starting the server: an unreadable or invalid
            // file fails startup with its path instead of silently loading nothing.
            let initial = files
                .iter()
                .map(|file| {
                    let src = std::fs::read_to_string(file)
                        .map_err(|e| anyhow::anyhow!("{file}: {e}"))?;
                    proto::parse_yaml_to_frame(&src)
                        .map_err(|e| anyhow::anyhow!("{file}: {e}"))
                })
                .collect::<anyhow::Result<Vec<_>>>()?;
            // mirror + console in one process: spawn the server, then run the
            // REPL on the main task. Ctrl-C / /quit exits the console; the
            // mirror dies with the process.
            let server = tokio::spawn(async move {
                if let Err(e) =
                    mirror::serve(port, trunk, std::path::PathBuf::from(dist), initial).await
                {
                    eprintln!("mirror error: {e}");
                }
            });
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            console::run(port).await?;
            server.abort();
            Ok(())
        }
        Cmd::Tojson { file } => {
            let src = std::fs::read_to_string(&file)?;
            let frame = proto::parse_yaml_to_frame(&src)?;
            println!("{}", serde_json::to_string_pretty(&frame)?);
            Ok(())
        }
        Cmd::Schema => {
            println!(
                "{}",
                serde_json::to_string_pretty(&stage::schema::exported())?
            );
            Ok(())
        }
        Cmd::Toacc { file } => {
            let src = std::fs::read_to_string(&file)?;
            let frame = stage::proto::parse_yaml_to_frame(&src)?;
            let bytes = content::codec::ActiveCodec::Acc.encode(&frame)?;
            let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            println!("{hex}");
            Ok(())
        }
        Cmd::Vocab => {
            let v = serde_json::json!({
                "accrete": accrete::wire_vocab(),
                "content": content::wire_vocab(),
            });
            println!("{}", serde_json::to_string_pretty(&v)?);
            Ok(())
        }
        Cmd::Decode { file } => {
            let bytes = std::fs::read(&file)?;
            let codec = content::codec::ActiveCodec::Acc;
            if let Ok(frame) = codec.decode::<Vec<content::Content<accrete::Accrete>>>(&bytes) {
                println!("{}", serde_json::to_string_pretty(&frame)?);
                return Ok(());
            }
            let out = codec.decode::<content::Outflow>(&bytes)?;
            println!("{}", serde_json::to_string_pretty(&out)?);
            Ok(())
        }
    }
}
