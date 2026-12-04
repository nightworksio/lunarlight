//! Layer 2, engines: reading the statement files a bank exports into one
//! model.
//!
//! CAMT.053, MT940, CODA and each bank's CSV say the same things in
//! different dialects, and every bank bends its dialect a little. The
//! readers turn each into one `Statement`, check that the opening balance
//! plus the entries gives the closing balance, and refuse a file over its
//! size ceiling. Amounts are whole minor units and a currency code, never a
//! float. It reads files a person exported. It logs in nowhere.
//!
//! The PHP and TypeScript implementations answer the same cases, in
//! `vectors/statement/`.
//!
//! TODO(P2.3): port Beatrax's banking, CSV and PayPal adapters and its
//! detectors, and add CODA. Nothing is here yet.

#![forbid(unsafe_code)]
