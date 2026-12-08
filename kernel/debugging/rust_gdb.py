#!/usr/bin/env python3
"""
GDB Python Script for Rust Kernel Module Debugging
Provides pretty printers and helpers for Rust types in kernel modules
"""

import gdb
import re
from typing import Optional, Iterator, Any

# ============================================================================
# Rust Type Pretty Printers
# ============================================================================

class RustStringPrinter:
    """Pretty printer for Rust String and &str"""

    def __init__(self, val: gdb.Value):
        self.val = val

    def to_string(self) -> str:
        try:
            # String struct: { ptr: *mut u8, len: usize, cap: usize }
            ptr = self.val['ptr']
            length = self.val['len']
            if ptr.is_zero():
                return '""'
            data = ptr.string(length=length)
            return f'"{data}"'
        except Exception:
            return "<corrupted String>"

    def display_hint(self) -> str:
        return 'string'


class RustStrPrinter:
    """Pretty printer for &str (fat pointer)"""

    def __init__(self, val: gdb.Value):
        self.val = val

    def to_string(self) -> str:
        try:
            # &str is a fat pointer: { data: *const u8, len: usize }
            ptr = self.val['data'] if 'data' in self.val else self.val[0]
            length = self.val['len'] if 'len' in self.val else self.val[1]
            if ptr.is_zero():
                return '""'
            data = ptr.string(length=length)
            return f'"{data}"'
        except Exception:
            return "<corrupted &str>"

    def display_hint(self) -> str:
        return 'string'


class RustVecPrinter:
    """Pretty printer for Vec<T>"""

    def __init__(self, val: gdb.Value):
        self.val = val

    def to_string(self) -> str:
        try:
            ptr = self.val['ptr']
            length = self.val['len']
            capacity = self.val['cap']
            if ptr.is_zero():
                return f'Vec<{self._get_element_type()}> [] (capacity {capacity})'

            elem_type = self._get_element_type()
            elements = []
            for i in range(min(length, 10)):  # Limit display
                elem_ptr = ptr + i
                elements.append(str(elem_ptr.dereference()))

            if length > 10:
                elements.append(f"... ({length} total)")

            return f'Vec<{elem_type}> [{", ".join(elements)}]'
        except Exception:
            return "<corrupted Vec>"

    def _get_element_type(self) -> str:
        # Extract element type from Vec<T> template
        type_str = str(self.val.type)
        match = re.search(r'Vec<(.+)>', type_str)
        return match.group(1) if match else 'T'

    def children(self) -> Iterator[tuple[str, gdb.Value]]:
        try:
            ptr = self.val['ptr']
            length = self.val['len']
            for i in range(length):
                elem_ptr = ptr + i
                yield f'[{i}]', elem_ptr.dereference()
        except Exception:
            pass


class RustOptionPrinter:
    """Pretty printer for Option<T>"""

    def __init__(self, val: gdb.Value):
        self.val = val

    def to_string(self) -> str:
        try:
            # Option<T> is an enum with discriminant
            discriminant = self.val['_discriminant'] if '_discriminant' in self.val else self.val[0]
            if discriminant == 0:
                return "None"
            elif discriminant == 1:
                some_val = self.val['0'] if '0' in self.val else self.val[1]
                return f"Some({some_val})"
            return f"Option<{self._get_inner_type()}> (discriminant={discriminant})"
        except Exception:
            return "<corrupted Option>"

    def _get_inner_type(self) -> str:
        type_str = str(self.val.type)
        match = re.search(r'Option<(.+)>', type_str)
        return match.group(1) if match else 'T'


class RustResultPrinter:
    """Pretty printer for Result<T, E>"""

    def __init__(self, val: gdb.Value):
        self.val = val

    def to_string(self) -> str:
        try:
            discriminant = self.val['_discriminant'] if '_discriminant' in self.val else self.val[0]
            if discriminant == 0:
                ok_val = self.val['0'] if '0' in self.val else self.val[1]
                return f"Ok({ok_val})"
            elif discriminant == 1:
                err_val = self.val['0'] if '0' in self.val else self.val[1]
                return f"Err({err_val})"
            return f"Result (discriminant={discriminant})"
        except Exception:
            return "<corrupted Result>"


class RustBoxPrinter:
    """Pretty printer for Box<T>"""

    def __init__(self, val: gdb.Value):
        self.val = val

    def to_string(self) -> str:
        try:
            ptr = self.val['pointer'] if 'pointer' in self.val else self.val['0']
            if ptr.is_zero():
                return "Box::<null>"
            inner = ptr.dereference()
            return f"Box({inner})"
        except Exception:
            return "<corrupted Box>"

    def children(self) -> Iterator[tuple[str, gdb.Value]]:
        try:
            ptr = self.val['pointer'] if 'pointer' in self.val else self.val['0']
            if not ptr.is_zero():
                yield 'value', ptr.dereference()
        except Exception:
            pass


class RustArcPrinter:
    """Pretty printer for Arc<T>"""

    def __init__(self, val: gdb.Value):
        self.val = val

    def to_string(self) -> str:
        try:
            ptr = self.val['pointer'] if 'pointer' in self.val else self.val['0']
            if ptr.is_zero():
                return "Arc::<null>"
            # ArcInner { strong: AtomicUsize, weak: AtomicUsize, data: T }
            inner = ptr.dereference()
            strong = inner['strong']['v'] if 'strong' in inner else '?'
            weak = inner['weak']['v'] if 'weak' in inner else '?'
            data = inner['data'] if 'data' in inner else inner
            return f"Arc(strong={strong}, weak={weak}, {data})"
        except Exception:
            return "<corrupted Arc>"


class RustMutexPrinter:
    """Pretty printer for Mutex<T>"""

    def __init__(self, val: gdb.Value):
        self.val = val

    def to_string(self) -> str:
        try:
            # Mutex { lock: RawMutex, data: UnsafeCell<T> }
            data_field = self.val['data'] if 'data' in self.val else self.val['1']
            inner = data_field['value'] if 'value' in data_field else data_field
            return f"Mutex({inner})"
        except Exception:
            return "<corrupted Mutex>"


# ============================================================================
# Kernel-Specific Printers
# ============================================================================

class KernelModulePrinter:
    """Pretty printer for struct module"""

    def __init__(self, val: gdb.Value):
        self.val = val

    def to_string(self) -> str:
        try:
            name = self.val['name'].string() if 'name' in self.val else "?"
            state = self.val['state'] if 'state' in self.val else "?"
            return f"module({name}, state={state})"
        except Exception:
            return "<corrupted module>"


class KernelTaskStructPrinter:
    """Pretty printer for struct task_struct"""

    def __init__(self, val: gdb.Value):
        self.val = val

    def to_string(self) -> str:
        try:
            pid = self.val['pid'] if 'pid' in self.val else self.val['tgid']
            comm = self.val['comm'].string() if 'comm' in self.val else "?"
            state = self.val['__state'] if '__state' in self.val else self.val['state']
            return f"task_struct(pid={pid}, comm={comm}, state={state})"
        except Exception:
            return "<corrupted task_struct>"


# ============================================================================
# Printer Registration
# ============================================================================

def build_pretty_printer() -> gdb.printing.RegexpCollectionPrettyPrinter:
    """Build the pretty printer collection"""
    pp = gdb.printing.RegexpCollectionPrettyPrinter("rust_kernel")

    # Rust std types
    pp.add_printer('String', '^alloc::string::String$', RustStringPrinter)
    pp.add_printer('&str', '^&str$', RustStrPrinter)
    pp.add_printer('Vec', '^alloc::vec::Vec<.*>$', RustVecPrinter)
    pp.add_printer('Option', '^core::option::Option<.*>$', RustOptionPrinter)
    pp.add_printer('Result', '^core::result::Result<.*>$', RustResultPrinter)
    pp.add_printer('Box', '^alloc::boxed::Box<.*>$', RustBoxPrinter)
    pp.add_printer('Arc', '^alloc::sync::Arc<.*>$', RustArcPrinter)
    pp.add_printer('Mutex', '^kernel::sync::Mutex<.*>$', RustMutexPrinter)

    # Kernel types
    pp.add_printer('module', '^struct module$', KernelModulePrinter)
    pp.add_printer('task_struct', '^struct task_struct$', KernelTaskStructPrinter)

    return pp


# Register printers when loaded
def register_printers(obj: gdb.Objfile) -> None:
    """Register pretty printers with GDB"""
    obj.pretty_printers.append(build_pretty_printer())
    print("Rust kernel module pretty printers loaded")


# ============================================================================
# GDB Commands
# ============================================================================

class RustBacktraceCommand(gdb.Command):
    """Print Rust backtrace for current thread"""

    def __init__(self):
        super().__init__("rust_bt", gdb.COMMAND_STACK, gdb.COMPLETE_NONE)

    def invoke(self, arg: str, from_tty: bool) -> None:
        try:
            # Try to get Rust backtrace
            frame = gdb.selected_frame()
            while frame:
                func = frame.name()
                if func and ('rust_' in func or 'core::' in func or 'alloc::' in func):
                    print(f"  {func} at {frame.pc()}")
                frame = frame.older()
        except Exception as e:
            print(f"Error: {e}")


class KernelModuleListCommand(gdb.Command):
    """List loaded kernel modules with addresses"""

    def __init__(self):
        super().__init__("lsmod", gdb.COMMAND_DATA, gdb.COMPLETE_NONE)

    def invoke(self, arg: str, from_tty: bool) -> None:
        try:
            modules_addr = gdb.parse_and_eval('modules')
            mod = modules_addr['next']
            while mod != modules_addr.address:
                mod_entry = gdb.Value(mod).cast(gdb.lookup_type('struct module').pointer())
                name = mod_entry['name'].string()
                state = mod_entry['state']
                core_base = mod_entry['core_layout']['base']
                core_size = mod_entry['core_layout']['size']
                print(f"{name:30s} state={state} base=0x{core_base:x} size=0x{core_size:x}")
                mod = mod_entry['list']['next']
        except Exception as e:
            print(f"Error: {e}")


class AddModuleSymbolsCommand(gdb.Command):
    """Add symbol file for loaded kernel module"""

    def __init__(self):
        super().__init__("add_mod_sym", gdb.COMMAND_DATA, gdb.COMPLETE_FILENAME)

    def invoke(self, arg: str, from_tty: bool) -> None:
        args = gdb.string_to_argv(arg)
        if len(args) < 2:
            print("Usage: add_mod_sym <module.ko> <module_name>")
            return

        ko_path = args[0]
        mod_name = args[1]

        try:
            # Find module in kernel list
            modules_addr = gdb.parse_and_eval('modules')
            mod = modules_addr['next']
            while mod != modules_addr.address:
                mod_entry = gdb.Value(mod).cast(gdb.lookup_type('struct module').pointer())
                if mod_entry['name'].string() == mod_name:
                    base = mod_entry['core_layout']['base']
                    print(f"Adding symbols for {mod_name} at 0x{base:x}")
                    gdb.execute(f'add-symbol-file {ko_path} {base}')
                    return
                mod = mod_entry['list']['next']
            print(f"Module {mod_name} not found")
        except Exception as e:
            print(f"Error: {e}")


# Register commands
RustBacktraceCommand()
KernelModuleListCommand()
AddModuleSymbolsCommand()

# Auto-load if in GDB
if __name__ == '__main__' or 'gdb' in globals():
    try:
        gdb.current_objfile().pretty_printers.append(build_pretty_printer())
    except Exception:
        pass