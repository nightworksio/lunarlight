package lunarlight

import (
	"os"
	"os/exec"
	"testing"
)

// The program the documentation opens with, testdata/first, is built as an
// application's is and prints what its comment says. It is a package of its
// own, which no `./...` names, so the module's packages are what is measured.
func TestTheFirstProgramPrintsNoSecret(t *testing.T) {
	run := exec.CommandContext(t.Context(), "go", "run", "./testdata/first")
	run.Stderr = os.Stderr
	printed, err := run.Output()
	if err != nil {
		t.Fatalf("it did not run: %v", err)
	}
	if string(printed) != "login failed for [REDACTED]\n" {
		t.Fatalf("it printed %q", printed)
	}
}
