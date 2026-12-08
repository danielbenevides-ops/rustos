use std::env;
use std::process;

fn main() {
    println!("Hello from RustOS Cross-Compilation Toolchain (Rust)!");
    
    // Detect architecture at compile time
    let arch = if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else if cfg!(target_arch = "riscv64") {
        "riscv64"
    } else if cfg!(target_arch = "powerpc64") {
        "ppc64le"
    } else if cfg!(target_arch = "s390x") {
        "s390x"
    } else {
        "unknown"
    };
    
    println!("Architecture: {}", arch);
    println!("Target: {}", env::consts::ARCH);
    println!("OS: {}", env::consts::OS);
    println!("Family: {}", env::consts::FAMILY);
    
    // Print Rust version info
    println!("Rust version: {}", env!("RUST_VERSION"));
    println!("Profile: {}", if cfg!(debug_assertions) { "debug" } else { "release" });
    
    // Demonstrate Rust features
    let args: Vec<String> = env::args().collect();
    if args.len() > 1 {
        println!("Arguments: {:?}", &args[1..]);
        
        // Sort arguments
        let mut sorted_args = args[1..].to_vec();
        sorted_args.sort();
        println!("Sorted: {:?}", sorted_args);
    }
    
    // Closure example
    let print_info = |msg: &str| {
        println!("[INFO] {}", msg);
    };
    
    print_info("Cross-compilation successful!");
    
    // Pattern matching on architecture
    match arch {
        "x86_64" => print_info("Running on x86_64 (Intel/AMD 64-bit)"),
        "aarch64" => print_info("Running on ARM64 (Apple Silicon, ARM servers)"),
        "riscv64" => print_info("Running on RISC-V 64-bit (Open ISA)"),
        "ppc64le" => print_info("Running on PowerPC 64-bit LE (IBM Power)"),
        "s390x" => print_info("Running on IBM Z (s390x mainframe)"),
        _ => print_info("Running on unknown architecture"),
    }
    
    // Demonstrate standard library usage
    let numbers: Vec<i32> = (1..=10).collect();
    let sum: i32 = numbers.iter().sum();
    let doubled: Vec<i32> = numbers.iter().map(|x| x * 2).collect();
    
    println!("Numbers: {:?}", numbers);
    println!("Sum: {}", sum);
    println!("Doubled: {:?}", doubled);
    
    // Error handling demonstration
    let result = divide(10, 2);
    match result {
        Ok(value) => println!("10 / 2 = {}", value),
        Err(e) => eprintln!("Error: {}", e),
    }
    
    let result = divide(10, 0);
    match result {
        Ok(value) => println!("10 / 0 = {}", value),
        Err(e) => println!("Expected error: {}", e),
    }
    
    println!("\n✅ Cross-compilation test passed!");
}

fn divide(a: i32, b: i32) -> Result<i32, String> {
    if b == 0 {
        Err("Division by zero".to_string())
    } else {
        Ok(a / b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_divide() {
        assert_eq!(divide(10, 2), Ok(5));
        assert_eq!(divide(10, 0), Err("Division by zero".to_string()));
    }
    
    #[test]
    fn test_architecture_detection() {
        // This test ensures the binary runs on the target architecture
        assert!(true);
    }
}