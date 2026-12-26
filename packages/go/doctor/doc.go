// Package doctor makes a doctor's report from what its checks found, and
// renders it seven ways: as text, as JSON, as GitHub Actions annotations,
// as a step's summary in Markdown, as SARIF, as GitLab's Code Quality and
// as the annotations of a check run, with the engine of the Rust crate
// lunarlight-doctor.
//
// What a check saw is [Evidence], whose value is a [secret.Text]: no
// rendering shows a secret's value. It is written as its redaction, and a
// value that is a credential and nothing else is null in the JSON.
package doctor
