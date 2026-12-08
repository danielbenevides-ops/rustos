"""{{name}} - {{description}}

A rustOS Python package.
"""

__version__ = "{{version}}"
__author__ = "rustOS Team"
__email__ = "team@rustos.org"
__license__ = "MIT"

from .core import hello, version

__all__ = ["hello", "version"]