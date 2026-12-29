//! The suite of every key-value store over a branch, in a model of the three
//! forges' APIs in this process, and what the store does where a forge
//! refuses, fails or holds what the store did not write.

#[cfg(test)]
mod absent;
#[cfg(test)]
mod listing;
#[cfg(test)]
mod making;
#[cfg(test)]
mod model;
#[cfg(test)]
mod modelled;
#[cfg(test)]
mod moving;
