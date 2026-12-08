/**
 * test_{{name}}.c - Unit tests for {{name}}
 */

#include "{{name}}.h"
#include <assert.h>
#include <string.h>

static void
test_hello(void)
{
    const char *result = {{name}}_hello();
    assert(result != NULL);
    assert(strcmp(result, "Hello, world!") == 0);
}

static void
test_version(void)
{
    const char *version = {{name}}_version();
    assert(version != NULL);
    assert(strcmp(version, "{{version}}") == 0);
}

int
main(void)
{
    test_hello();
    test_version();
    return 0;
}