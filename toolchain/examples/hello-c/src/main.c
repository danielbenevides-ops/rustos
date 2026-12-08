#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char *argv[]) {
    printf("Hello from RustOS Cross-Compilation Toolchain!\n");
    printf("Architecture: %s\n",
#ifdef __x86_64__
        "x86_64"
#elif defined(__aarch64__)
        "aarch64"
#elif defined(__riscv)
        "riscv64"
#elif defined(__powerpc64le__)
        "ppc64le"
#elif defined(__s390x__)
        "s390x"
#else
        "unknown"
#endif
    );
    printf("Compiler: %s\n", __VERSION__);
    printf("C Standard: %ld\n", __STDC_VERSION__);
    
    if (argc > 1) {
        printf("Arguments: ");
        for (int i = 1; i < argc; i++) {
            printf("%s ", argv[i]);
        }
        printf("\n");
    }
    
    return 0;
}