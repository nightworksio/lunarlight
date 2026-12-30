//! The application asked as a client asks it, with no server: each test
//! starts it over a database of its own, in memory.

use std::error::Error;

use lunarlight_contract::{Contract, diff};
use lunarlight_moth::TestHost;
use lunarlight_moth_contract::AppContract;
use lunarlight_moth_tokio::{Backend, Store};
use serde_json::json;

use field_notes::{Context, app};

/// The application, started over a database in memory.
async fn started() -> Result<TestHost<Context>, Box<dyn Error>> {
    let store = Store::open(&Backend::Memory).await?;
    Ok(TestHost::start(app(store)?).await?)
}

#[tokio::test]
async fn a_note_is_added_and_listed() -> Result<(), Box<dyn Error>> {
    let host = started().await?;
    let added = host
        .post("/notes")
        .header("x-api-version", "1")
        .json(&json!({"text": "Buy milk"}))
        .send()
        .await?;
    added.status(201)?.json_at("/text", &json!("Buy milk"))?;
    let listed = host
        .get("/notes")
        .header("x-api-version", "1")
        .send()
        .await?;
    listed
        .status(200)?
        .json_at("/notes/0/text", &json!("Buy milk"))?;
    Ok(())
}

#[tokio::test]
async fn a_note_with_no_text_is_refused_by_its_place() -> Result<(), Box<dyn Error>> {
    let host = started().await?;
    let refused = host
        .post("/notes")
        .header("x-api-version", "1")
        .json(&json!({"text": ""}))
        .send()
        .await?;
    refused.errors(&[("/text", "minLength")])?;
    Ok(())
}

#[tokio::test]
async fn a_request_that_names_no_version_is_refused() -> Result<(), Box<dyn Error>> {
    let host = started().await?;
    host.get("/notes").send().await?.status(400)?;
    host.get("/health").send().await?.status(200)?.text("ok")?;
    Ok(())
}

#[tokio::test]
async fn the_released_contract_still_holds() -> Result<(), Box<dyn Error>> {
    let released = Contract::read(include_str!("../openapi.json"))?;
    let built = app(Store::open(&Backend::Memory).await?)?;
    let contract = built
        .contract()
        .ok_or("the application describes its routes")?;
    diff(&released, contract).holds()?;
    Ok(())
}
