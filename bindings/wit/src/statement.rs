//! A bank's export, read.

use lunarlight_bridge::statement;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::statement::{
    Failure, Format, Guest, Options, Refusal, Statements,
};
use crate::crossing::{Request, answered, quiet};

refused!(Failure, Refusal);

impl Guest for Component {
    fn detect(bytes: Vec<u8>) -> Option<Format> {
        quiet();
        let name = statement::detect(&bytes)?;
        serde_json::from_value(name.into()).ok()
    }

    fn formats() -> Vec<Format> {
        quiet();
        answered(&statement::formats()).unwrap_or_default()
    }

    fn check_options(options: Options) -> Result<(), Failure> {
        Ok(statement::check_options(&Request::of(&options)?.text())?)
    }

    fn read_statements(bytes: Vec<u8>, options: Options) -> Result<Statements, Failure> {
        let read = statement::read_statements(&bytes, &Request::of(&options)?.text())?;
        Ok(answered(&read)?)
    }
}
