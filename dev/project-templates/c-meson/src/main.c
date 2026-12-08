/**
 * main.c - {{description}} main entry point
 */

#include "{{name}}.h"
#include <stdio.h>
#include <stdlib.h>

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
    printf("Built with Meson %s\n", meson_version());
}

int
main(int argc, char *argv[])
{
    gboolean show_help = FALSE;
    gboolean show_version = FALSE;
    gboolean greet = FALSE;

    GOptionEntry entries[] = {
        { "help", 'h', 0, G_OPTION_ARG_NONE, &show_help, "Show help message", NULL },
        { "version", 'v', 0, G_OPTION_ARG_NONE, &show_version, "Show version", NULL },
        { "greet", 'g', 0, G_OPTION_ARG_NONE, &greet, "Print greeting", NULL },
        { NULL }
    };

    GError *error = NULL;
    GOptionContext *context = g_option_context_new("- {{description}}");
    g_option_context_add_main_entries(context, entries, NULL);

    if (!g_option_context_parse(context, &argc, &argv, &error)) {
        g_printerr("Option parsing failed: %s\n", error->message);
        g_error_free(error);
        g_option_context_free(context);
        return EXIT_FAILURE;
    }

    g_option_context_free(context);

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

    // Default action
    print_usage(argv[0]);
    return EXIT_SUCCESS;
}