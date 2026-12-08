package main

import (
	"flag"
	"fmt"
	"os"
)

// Version information set at build time
var (
	Version   = "{{version}}"
	GitCommit = "unknown"
	BuildDate = "unknown"
)

func main() {
	var (
		showHelp    = flag.Bool("h", false, "Show help message")
		showVersion = flag.Bool("v", false, "Show version information")
		greet       = flag.Bool("g", false, "Print greeting")
	)

	flag.Usage = func() {
		fmt.Fprintf(os.Stderr, "Usage: %s [OPTIONS]\n", os.Args[0])
		fmt.Fprintln(os.Stderr, "\nOptions:")
		flag.PrintDefaults()
	}

	flag.Parse()

	if *showHelp {
		flag.Usage()
		os.Exit(0)
	}

	if *showVersion {
		fmt.Printf("{{name}} version %s\n", Version)
		fmt.Printf("Git commit: %s\n", GitCommit)
		fmt.Printf("Build date: %s\n", BuildDate)
		os.Exit(0)
	}

	if *greet {
		fmt.Println("Hello, world!")
		os.Exit(0)
	}

	flag.Usage()
	os.Exit(1)
}