/**
 * test_{{name}}.c - Unit tests for {{name}}
 */

#include "{{name}}.h"
#include <glib.h>

static void
test_hello(void)
{
    const char *result = {{name}}_hello();
    g_assert_nonnull(result);
    g_assert_cmpstr(result, ==, "Hello, world!");
}

static void
test_version(void)
{
    const char *version = {{name}}_version();
    g_assert_nonnull(version);
    g_assert_cmpstr(version, ==, "{{version}}");
}

int
main(int argc, char *argv[])
{
    g_test_init(&argc, &argv, NULL);

    g_test_add_func("/{{name}}/hello", test_hello);
    g_test_add_func("/{{name}}/version", test_version);

    return g_test_run();
}