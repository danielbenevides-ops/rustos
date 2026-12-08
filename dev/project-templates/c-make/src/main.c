/**
 * main.c - {{description}} main entry point
 */

#include "{{name}}.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void
print_usage(const char *prog_name)
{
    printf("Usage: %s [OPTIONS]\n", prog_name);
    printf("\nOptions:\n");
    printf("  -h, --help       Show this help message\n");
    printf("  -v, --version    Show version information\n");
    printf("  -g, --greet      Print greeting\n");
}

static void
print_version(void)
{
    printf("{{name}} version %s\n", {{name}}_version());
}

int
main(int argc, char *argv[])
{
    int show_help = 0;
    int show_version = 0;
    int greet = 0;

    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "-h") == 0 || strcmp(argv[i], "--help") == 0) {
            show_help = 1;
        } else if (strcmp(argv[i], "-v") == 0 || strcmp(argv[i], "--version") == 0) {
            show_version = 1;
        } else if (strcmp(argv[i], "-g") == 0 || strcmp(argv[i], "--greet") == 0) {
            greet = 1;
        }
    }

    if (show_help) {
        print_usage(argv[0]);
        return EXIT_SUCCESS;
    }

    if (show_version) {
        print_version();
        return EXIT_SUCCESS;
    }

    if (greet) {
        printf("%s\n", {{name}}_hello());
        return EXIT_SUCCESS;
    }

    print_usage(argv[0]);
    return EXIT_SUCCESS;
}