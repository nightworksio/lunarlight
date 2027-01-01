//! The policy between the two ports it stands on, each of them a fake.
//!
//! They are tested from here because the fakes implement the ports of the crate
//! as it is built for others, which are no unit test's.

#[cfg(test)]
mod bound;
#[cfg(test)]
mod connect;
#[cfg(test)]
mod deadline;
#[cfg(test)]
mod egress;
#[cfg(test)]
mod following;
#[cfg(test)]
mod keeping;
#[cfg(test)]
mod one_label;
#[cfg(test)]
mod outward;
#[cfg(test)]
mod resolver;
#[cfg(test)]
mod shared;
#[cfg(test)]
mod streamed;
#[cfg(test)]
mod tunnel;
