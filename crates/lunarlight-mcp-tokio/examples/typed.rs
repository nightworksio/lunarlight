//! The server of `weather` with its one tool written as a function of types: the
//! schema a client reads comes from `City`, and nothing here reads JSON.
//!
//! ```bash
//! cargo run -p lunarlight-mcp-tokio --features typed --example typed
//! ```

use std::error::Error;
use std::time::Duration;

use lunarlight_mcp::typed::{About, Input, Structured, ToolError};
use lunarlight_mcp::{Info, Limits, Server};
use lunarlight_mcp_tokio::{Caller, Serve, Tools};
use lunarlight_typed::Typed;
use serde::{Deserialize, Serialize};
use tokio::time::sleep;

/// What a client asks the weather of.
#[derive(Deserialize)]
struct City {
    city: String,
}

impl Typed for City {
    const NAME: &str = "City";
    const SCHEMA: &str = r#"{"type":"object","properties":{"city":{"type":"string","minLength":1}},"required":["city"]}"#;
}

/// The weather there.
#[derive(Serialize)]
struct Forecast {
    rain: bool,
}

impl Typed for Forecast {
    const NAME: &str = "Forecast";
    const SCHEMA: &str =
        r#"{"type":"object","properties":{"rain":{"type":"boolean"}},"required":["rain"]}"#;
}

async fn forecast(
    Input(City { city }): Input<City>,
    caller: Caller,
) -> Result<Structured<Forecast>, ToolError> {
    caller.progress(1.0, Some(2.0), Some("Asking the station."));
    sleep(Duration::from_millis(100)).await;
    match city.as_str() {
        "Atlantis" => Err(ToolError::shown("No station is left there.")),
        city => Ok(Structured(Forecast {
            rain: city == "Utrecht",
        })),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let server = Server::new(Info::new("weather", "1.0.0"), Limits::new());
    let about = About::reads("forecast", "Says the weather in a city.");
    let (server, answer) = Tools::new(server).tool(about, forecast)?.into_parts();
    Serve::new(server).stdio(answer).await?;
    Ok(())
}
