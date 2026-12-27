# LunarlightDoctor

What a doctor found, made once and rendered for each reader: a person, a
pull request, a code scanner.

```swift
import LunarlightDoctor

let report = try Report("doctor", [
    Check("disk", title: "Disk", status: .warn, what: "4 GB are left.", means: "A build may fail.",
        todo: "Empty the cache."),
])
print(try report.text())
exit(Int32(try report.exitCode(warn: 0, fail: 1)))
```

It is rendered as text, JSON, Markdown, SARIF, GitHub's annotations and
GitLab's Code Quality. The evidence of a check may carry secrets, which
every rendering redacts.

Every answer is the engine's, the Rust crate `lunarlight-doctor`, and `swift
test` holds the module to the vectors of `vectors/doctor/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
