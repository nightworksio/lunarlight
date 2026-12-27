// `LunarlightSecret`: a secret's value, which nothing prints, and the rules
// that keep a credential out of what an operator is shown.
//
// The module is Swift's own, as every language's is: what it holds is small,
// and crossing into the engine would cost more than the work. A host alone
// is read by the engine, since an A-label is read with IDNA's tables, which
// the module does not hold.

import Lunarlight

/// The part of the engine that reads a host.
let engine = Component("secret")
