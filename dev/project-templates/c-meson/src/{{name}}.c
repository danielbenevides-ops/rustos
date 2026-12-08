/**
 * {{name}}.c - {{description}}
 * 
 * A rustOS C library implementation.
 */

#include "{{name}}.h"
#include <glib.h>
#include <string.h>

/**
 * hello:
 * 
 * Returns a greeting string.
 * 
 * Returns: (transfer none): A static greeting string.
 */
const char *
{{name}}_hello(void)
{
    return "Hello, world!";
}

/**
 * {{name}}_version:
 * 
 * Returns the library version.
 * 
 * Returns: (transfer none): Version string.
 */
const char *
{{name}}_version(void)
{
    return "{{version}}";
}