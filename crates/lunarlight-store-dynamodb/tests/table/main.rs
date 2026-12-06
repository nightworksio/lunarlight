//! The suite of every key-value store over a table: in a model of DynamoDB's
//! API in this process on every run, and through DynamoDB Local where one is
//! given.

#[cfg(test)]
mod local;
#[cfg(test)]
mod model;
#[cfg(test)]
mod modelled;
