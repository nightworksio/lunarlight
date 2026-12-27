//! A server of one tool, `forecast`, that a client of the Model Context
//! Protocol starts and speaks with over its standard input and output.
//!
//! ```bash
//! cargo run -p lunarlight-mcp-tokio --example weather
//! ```
//!
//! A forecast takes a tenth of a second for each byte of its arguments,
//! and says how far it has come, so a client may cancel one under way.

use std::error::Error;
use std::time::Duration;

use lunarlight_mcp::{Ask, Content, Info, Limits, Outcome, Server, Tool, ToolResult};
use lunarlight_mcp_tokio::{Caller, Ended, Serve};
use tokio::time::sleep;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    serve().await?;
    Ok(())
}

/// Serves the forecast until the client is done with it or a signal stops it.
///
/// # Errors
///
/// Where the tool's schema is refused, or the client cannot be read or
/// answered.
pub async fn serve() -> Result<Ended, Box<dyn Error>> {
    let input = r#"{"type":"object","properties":{"city":{"type":"string"}},"required":["city"]}"#;
    let forecast = Tool::new("forecast", input).description("The weather in a city.");
    let server = Server::new(Info::new("weather", "1.0.0"), Limits::new()).tool(forecast)?;
    Ok(Serve::new(server).stdio(answer).await?)
}

/// Answers each question a client asks: the one tool's.
async fn answer(ask: Ask, caller: Caller) -> Outcome {
    // A client asks only for what the server lists, so this is the forecast.
    let Ask::Tool { arguments, .. } = ask else {
        return Outcome::Failed;
    };
    // The arguments were held to the tool's schema, and are its JSON.
    let steps = u32::try_from(arguments.len()).unwrap_or(u32::MAX);
    for step in 1..=steps {
        sleep(Duration::from_millis(100)).await;
        caller.progress(f64::from(step), Some(f64::from(steps)), None);
    }
    Outcome::Tool(ToolResult::new(vec![Content::text("Rain.")]))
}
