# Not carried by the extension

These vectors write base64 in the standard alphabet without padding. The
extension carries no `encoding` of its own (SPEC.md 2.3): its classes of
`crypto` and `http` hand on base64 in the standard alphabet with padding
and the URL-safe one without, and hexadecimal written in lower case and
read in either. So it passes over every vector below this directory,
which the crate's runner and the TypeScript package answer.
