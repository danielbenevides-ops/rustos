/*
 * Kernel Module Linker Script for Rust Modules
 * Based on Linux kernel's module.lds with Rust-specific adjustments
 */

SECTIONS
{
    /* Read-only sections */
    .text : {
        *(.text.*)
        *(.text)
        *(.rodata.*)
        *(.rodata)
        *(.rodata.str.*)
        __start_rodata = .;
        __stop_rodata = .;
    }

    /* Rust-specific read-only sections */
    .rustc : {
        *(.rustc.*)
    }

    /* Read-write data sections */
    .data : {
        *(.data.*)
        *(.data)
        *(.bss.*)
        *(.bss)
        *(COMMON)
        __start_data = .;
        __stop_data = .;
    }

    /* Kernel module specific sections */
    .modinfo : {
        __start_modinfo = .;
        *(.modinfo)
        __stop_modinfo = .;
    }

    .gnu.linkonce.this_module : {
        __start_this_module = .;
        *(.gnu.linkonce.this_module)
        __stop_this_module = .;
    }

    /* Exception handling */
    .eh_frame : {
        *(.eh_frame)
    }

    /* Debug info */
    .debug_info : { *(.debug_info) }
    .debug_abbrev : { *(.debug_abbrev) }
    .debug_line : { *(.debug_line) }
    .debug_frame : { *(.debug_frame) }
    .debug_str : { *(.debug_str) }
    .debug_loc : { *(.debug_loc) }
    .debug_ranges : { *(.debug_ranges) }

    /* Discard unwanted sections */
    /DISCARD/ : {
        *(.comment)
        *(.note.*)
        *(.eh_frame_hdr)
        *(.gnu.hash)
        *(.dynsym)
        *(.dynstr)
        *(.hash)
        *(.interp)
        *(.gnu.version*)
        *(.note.gnu.build-id)
    }
}

/* Entry point (not used for modules, but required) */
ENTRY(_start)

/* Output format */
OUTPUT_FORMAT("elf64-x86-64", "elf64-x86-64", "elf64-x86-64")
OUTPUT_ARCH(i386:x86-64)