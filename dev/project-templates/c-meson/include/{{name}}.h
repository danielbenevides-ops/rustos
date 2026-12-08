#ifndef {{NAME_UPPER}}_H
#define {{NAME_UPPER}}_H

#include <glib.h>

G_BEGIN_DECLS

/**
 * {{NAME_UPPER}}_VERSION:
 * 
 * The version of the {{name}} library.
 */
#define {{NAME_UPPER}}_VERSION "{{version}}"

/**
 * {{name}}_hello:
 * 
 * Returns a greeting string.
 * 
 * Returns: (transfer none): A static greeting string.
 */
const char *
{{name}}_hello(void);

/**
 * {{name}}_version:
 * 
 * Returns the library version string.
 * 
 * Returns: (transfer none): Version string.
 */
const char *
{{name}}_version(void);

G_END_DECLS

#endif /* {{NAME_UPPER}}_H */