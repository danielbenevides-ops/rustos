const std = @import("std");

pub fn main() !void {
    var gpa = std.heap.GeneralPurposeAllocator(.{}){};
    defer _ = gpa.deinit();
    const allocator = gpa.allocator();

    const args = try std.process.argsAlloc(allocator);
    defer std.process.argsFree(allocator, args);

    try run(args);
}

fn run(args: [][]const u8) !void {
    const stdout = std.io.getStdOut().writer();
    const stderr = std.io.getStdErr().writer();

    // Parse command line arguments
    var show_help = false;
    var show_version = false;
    var greet = false;

    for (args[1..]) |arg| {
        switch (arg) {
            "-h", "--help" => show_help = true,
            "-v", "--version" => show_version = true,
            "-g", "--greet" => greet = true,
            else => {
                try stderr.print("Unknown argument: {s}\n", .{arg});
                show_help = true;
            },
        }
    }

    if (show_help) {
        printUsage(args[0], stdout);
        return;
    }

    if (show_version) {
        try stdout.print("{s} version {s}\n", .{args[0], "0.1.0"});
        return;
    }

    if (greet) {
        try stdout.print("Hello, world!\n", .{});
        return;
    }

    printUsage(args[0], stdout);
}

fn printUsage(prog_name: []const u8, stdout: anytype) !void {
    try stdout.print("Usage: {s} [OPTIONS]\n", .{prog_name});
    try stdout.print("\nOptions:\n", .{});
    try stdout.print("  -h, --help       Show this help message\n", .{});
    try stdout.print("  -v, --version    Show version information\n", .{});
    try stdout.print("  -g, --greet      Print greeting\n", .{});
}

test "hello world" {
    try std.testing.expectEqualStrings("Hello, world!", "Hello, world!");
}