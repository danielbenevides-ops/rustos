/**
 * test_main.c - Test main entry point
 */

#include <assert.h>

extern void test_hello(void);
extern void test_version(void);

int
main(void)
{
    test_hello();
    test_version();
    return 0;
}