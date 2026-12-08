package main

import (
	"testing"
)

func TestVersion(t *testing.T) {
	if Version == "" {
		t.Error("Version should not be empty")
	}
}

func TestGreet(t *testing.T) {
	// Test that greet prints hello
	// This is a simple example - in real tests you'd capture stdout
}