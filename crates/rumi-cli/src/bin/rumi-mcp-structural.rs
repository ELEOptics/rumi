//! The `rumi-mcp-structural` server (spec E8-01).
#[tokio::main(flavor = "current_thread")]
async fn main() -> std::process::ExitCode {
    rumi_mcp::serve(rumi_mcp::Discipline::Structural).await
}
