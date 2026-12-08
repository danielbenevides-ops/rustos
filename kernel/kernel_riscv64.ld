/*
 * Kernel Module Linker Script for RISC-V 64-bit Rust Modules
 */

SECTIONS
{
    .text : {
        *(.text.*)
        *(.text)
        *(.rodata.*)
        *(.rodata)
        *(.rodata.str.*)
        __start_rodata = .;
        __stop_rodata = .;
    }

    .rustc : {
        *(.rustc.*)
    }

    .data : {
        *(.data.*)
        *(.data)
        *(.bss.*)
        *(.bss)
        *(COMMON)
        __start_data = .;
        __stop_data = .;
    }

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

    .eh_frame : {
        *(.eh_frame)
    }

    .debug_info : { *(.debug_info) }
    .debug_abbrev : { *(.debug_abbrev) }
    .debug_line : { *(.debug_line) }
    .debug_frame : { *(.debug_frame) }
    .debug_str : { *(.debug_str) }
    .debug_loc : { *(.debug_loc) }
    .debug_ranges : { *(.debug_ranges) }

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

ENTRY(_start)
OUTPUT_FORMAT("elf64-littleriscv", "elf64-littleriscv", "elf64-littleriscv")
OUTPUT_ARCH(riscv)