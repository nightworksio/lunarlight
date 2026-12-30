# Not carried by the TypeScript packages

These vectors ask for what a job writes to its log, line by line. `ci`
carries the run's ID token and JSON on one line of a log (`id-token/`
and `json/`) and nothing else a job writes, so the TypeScript package
passes over every vector below this directory. The crate's runner and
PHP's extension answer them.
