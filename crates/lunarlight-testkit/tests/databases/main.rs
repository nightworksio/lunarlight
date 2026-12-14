//! The suites that only a real database can prove.

#[cfg(test)]
mod sql;
#[cfg(all(test, feature = "lease", feature = "limit"))]
mod sql_kv;
