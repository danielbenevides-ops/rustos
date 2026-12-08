"""Command-line interface for {{name}}."""

import argparse
import sys

from .core import hello, version


def main(argv: list[str] | None = None) -> int:
    """Main entry point."""
    parser = argparse.ArgumentParser(
        prog="{{name}}",
        description="{{description}}",
    )
    parser.add_argument(
        "-v", "--version",
        action="version",
        version=f"%(prog)s {version()}",
    )
    parser.add_argument(
        "-g", "--greet",
        action="store_true",
        help="Print greeting",
    )

    args = parser.parse_args(argv)

    if args.greet:
        print(hello())
        return 0

    parser.print_help()
    return 1


if __name__ == "__main__":
    sys.exit(main())