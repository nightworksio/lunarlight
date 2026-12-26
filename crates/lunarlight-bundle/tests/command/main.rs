//! The command itself, run as a program: over tools that are scripts, and
//! over the real ones.

#[cfg(test)]
#[cfg(unix)]
mod real;
#[cfg(test)]
#[cfg(unix)]
mod stands_in;
