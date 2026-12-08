"""Core functionality for {{name}}."""

__version__ = "{{version}}"


def hello() -> str:
    """Return a greeting string.
    
    Returns:
        A static greeting string.
    """
    return "Hello, world!"


def version() -> str:
    """Return the package version.
    
    Returns:
        Version string.
    """
    return __version__