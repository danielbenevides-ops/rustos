"""Tests for {{name}} core functionality."""

import pytest

from {{name}}.core import hello, version


def test_hello() -> None:
    """Test hello function."""
    assert hello() == "Hello, world!"


def test_version() -> None:
    """Test version function."""
    assert version() == "{{version}}"