#include <iostream>
#include <string>
#include <vector>
#include <algorithm>

int main(int argc, char *argv[]) {
    std::cout << "Hello from RustOS Cross-Compilation Toolchain (C++)!" << std::endl;
    
    // Detect architecture
#ifdef __x86_64__
    std::cout << "Architecture: x86_64" << std::endl;
#elif defined(__aarch64__)
    std::cout << "Architecture: aarch64" << std::endl;
#elif defined(__riscv)
    std::cout << "Architecture: riscv64" << std::endl;
#elif defined(__powerpc64le__)
    std::cout << "Architecture: ppc64le" << std::endl;
#elif defined(__s390x__)
    std::cout << "Architecture: s390x" << std::endl;
#else
    std::cout << "Architecture: unknown" << std::endl;
#endif
    
    std::cout << "Compiler: " << __VERSION__ << std::endl;
    std::cout << "C++ Standard: " << __cplusplus << std::endl;
    
    // Demonstrate C++ features
    std::vector<std::string> args;
    for (int i = 1; i < argc; ++i) {
        args.push_back(argv[i]);
    }
    
    if (!args.empty()) {
        std::cout << "Arguments: ";
        for (const auto& arg : args) {
            std::cout << arg << " ";
        }
        std::cout << std::endl;
        
        std::sort(args.begin(), args.end());
        std::cout << "Sorted: ";
        for (const auto& arg : args) {
            std::cout << arg << " ";
        }
        std::cout << std::endl;
    }
    
    // Lambda example
    auto print_arch = [](const std::string& arch) {
        std::cout << "Running on " << arch << " architecture" << std::endl;
    };
    
#ifdef __x86_64__
    print_arch("x86_64");
#elif defined(__aarch64__)
    print_arch("aarch64");
#elif defined(__riscv)
    print_arch("riscv64");
#elif defined(__powerpc64le__)
    print_arch("ppc64le");
#elif defined(__s390x__)
    print_arch("s390x");
#else
    print_arch("unknown");
#endif
    
    return 0;
}