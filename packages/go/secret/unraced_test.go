//go:build !race

package secret_test

// raced is whether the race detector watches the tests, which makes each byte
// read cost many times what it does.
const raced = false
