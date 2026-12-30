//! A bank's export, read.

use lunarlight_bridge::statement;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::statement::{
    Failure, Format, Guest, Options, Refusal, Statements,
};
use crate::crossing::{Request, answered, quiet, unread};

refused!(Failure, Refusal);

impl Guest for Component {
    fn detect(bytes: Vec<u8>) -> Result<Option<Format>, Failure> {
        quiet();
        let detected = statement::detect(&bytes).map(|name| serde_json::from_value(name.into()));
        // A format the world has no case for is a fault of the component's,
        // not a text that is none.
        Ok(detected.transpose().map_err(|_| unread())?)
    }

    fn formats() -> Result<Vec<Format>, Failure> {
        quiet();
        Ok(answered(&statement::formats())?)
    }

    fn check_options(options: Options) -> Result<(), Failure> {
        Ok(statement::check_options(&Request::of(&options)?.text())?)
    }

    fn read_statements(bytes: Vec<u8>, options: Options) -> Result<Statements, Failure> {
        let read = statement::read_statements(&bytes, &Request::of(&options)?.text())?;
        Ok(answered(&read)?)
    }
}
