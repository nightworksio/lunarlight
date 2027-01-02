# Not carried by PHP's extension

A text written as a log that starts no command, on its own. PHP's
extension writes a log through `LogLine` and `inert_json`, whose vectors
are `log/` and `json/`, and carries no such call, so it passes over
every vector below this directory. The crate's runner and the TypeScript
package answer them.
