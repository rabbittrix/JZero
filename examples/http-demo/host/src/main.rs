//! Phase 5 smoke host: HTTP/1.1 + linked `HealthService_ping`.

use anyhow::Result;
use clap::Parser;
use jzero_runtime::{backend_name, listen_once, RequestLine, IOCP_ENABLED, IO_URING_ENABLED};

unsafe extern "C" {
    fn HealthService_ping() -> i64;
}

#[derive(Parser)]
#[command(name = "http-demo", about = "JZero HTTP + AOT ping demo")]
struct Cli {
    #[arg(long, default_value = "127.0.0.1:18080")]
    listen: String,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    println!(
        "http-demo on {} (io backend={}, iocp={}, io_uring={})",
        cli.listen,
        backend_name(),
        IOCP_ENABLED,
        IO_URING_ENABLED
    );
    listen_once(&cli.listen, handle)?;
    Ok(())
}

fn handle(req: &RequestLine) -> (u16, String, Vec<u8>) {
    if req.method == "GET" && req.path == "/ping" {
        let ping = unsafe { HealthService_ping() } as i32;
        let body = format!("{{\"ping\":{ping}}}\n");
        return (200, "OK".into(), body.into_bytes());
    }
    (
        404,
        "Not Found".into(),
        b"not found\n".to_vec(),
    )
}