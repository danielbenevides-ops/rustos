#!/bin/sh
# Load kernel modules from /etc/modules-load.d/

set -e

echo "Loading kernel modules..."

# Load modules from modules-load.d
if [ -d /etc/modules-load.d ]; then
    for conf in /etc/modules-load.d/*.conf; do
        [ -f "$conf" ] || continue
        while read -r module; do
            # Skip comments and empty lines
            case "$module" in
                \#*|"") continue ;;
            esac
            echo "  Loading module: $module"
            modprobe -q "$module" || echo "  Warning: failed to load $module"
        done < "$conf"
    done
fi

# Load modules from kernel command line (module=xxx)
for param in $(cat /proc/cmdline 2>/dev/null); do
    case "$param" in
        module=*)
            module="${param#module=}"
            echo "  Loading module from cmdline: $module"
            modprobe -q "$module" || echo "  Warning: failed to load $module"
            ;;
    esac
done

echo "Kernel modules loaded."