use android_bridge::mcp::AcbMcpServer;
use rmcp::{ServiceExt, transport::stdio};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let service = AcbMcpServer::default().serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
