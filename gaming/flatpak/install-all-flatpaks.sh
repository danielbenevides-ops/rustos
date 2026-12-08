#!/bin/bash
# Install all gaming Flatpaks for RUSTOS
# Run this script if xbps packages are unavailable or you prefer Flatpak

set -euo pipefail

FLATPAK_DIR="$(dirname "$0")"
FLATPAK_REFS=(
    "com.valvesoftware.Steam"
    "net.lutris.Lutris"
    "org.winehq.Wine"
    "org.freedesktop.Platform.VulkanLayer.ProtonGE"
    "com.feralinteractive.GameMode"
    "org.freedesktop.Platform.VulkanLayer.MangoHud"
    "com.valvesoftware.Steam.UdevRules"
    "org.freedesktop.Platform.VulkanLayer.dxvk"
    "org.freedesktop.Platform.VulkanLayer.VKD3D-Proton"
    "org.freedesktop.Platform.GL.default"
    "org.freedesktop.Platform.GL32.default"
    "org.freedesktop.Platform.VulkanLayer.BattlEye"
    "org.freedesktop.portal.Desktop"
    "org.freedesktop.Platform.CPUPOWER"
)

usage() {
    cat << EOF
Usage: $0 [OPTIONS]
Install all gaming Flatpaks for RUSTOS.

Options:
  -h, --help          Show this help
  -v, --verbose       Verbose output
  -d, --dry-run       Show what would be installed without installing
  -y, --yes           Assume yes to all prompts
  -u, --update        Update existing Flatpaks instead of installing
  --no-steam          Skip Steam
  --no-lutris         Skip Lutris
  --no-wine           Skip Wine
  --no-proton         Skip Proton-GE
  --no-gamemode       Skip GameMode
  --no-mangohud       Skip MangoHud
  --no-eac            Skip EAC support
  --no-dxvk           Skip DXVK
  --no-vkd3d          Skip VKD3D-Proton
  --no-mesa           Skip Mesa
  --no-zink           Skip Zink
  --no-battleye       Skip BattlEye support
  --no-portal         Skip xdg-desktop-portal
  --no-cpupower       Skip cpupower

Examples:
  $0                  # Install all gaming Flatpaks
  $0 --dry-run        # Show what would be installed
  $0 --no-steam       # Install all except Steam
  $0 --update         # Update all gaming Flatpaks

EOF
}

main() {
    local verbose=false
    local dry_run=false
    local assume_yes=false
    local update_mode=false
    local skip_steam=false
    local skip_lutris=false
    local skip_wine=false
    local skip_proton=false
    local skip_gamemode=false
    local skip_mangohud=false
    local skip_eac=false
    local skip_dxvk=false
    local skip_vkd3d=false
    local skip_mesa=false
    local skip_zink=false
    local skip_battleye=false
    local skip_portal=false
    local skip_cpupower=false
    
    while [[ $# -gt 0 ]]; do
        case $1 in
            -h|--help) usage; exit 0 ;;
            -v|--verbose) verbose=true ;;
            -d|--dry-run) dry_run=true ;;
            -y|--yes) assume_yes=true ;;
            -u|--update) update_mode=true ;;
            --no-steam) skip_steam=true ;;
            --no-lutris) skip_lutris=true ;;
            --no-wine) skip_wine=true ;;
            --no-proton) skip_proton=true ;;
            --no-gamemode) skip_gamemode=true ;;
            --no-mangohud) skip_mangohud=true ;;
            --no-eac) skip_eac=true ;;
            --no-dxvk) skip_dxvk=true ;;
            --no-vkd3d) skip_vkd3d=true ;;
            --no-mesa) skip_mesa=true ;;
            --no-zink) skip_zink=true ;;
            --no-battleye) skip_battleye=true ;;
            --no-portal) skip_portal=true ;;
            --no-cpupower) skip_cpupower=true ;;
            *) echo "Unknown option: $1"; usage; exit 1 ;;
        esac
        shift
    done
    
    # Check if flatpak is installed
    if ! command -v flatpak &> /dev/null; then
        echo "Error: flatpak not found. Please install flatpak first."
        echo "  xbps-install -S flatpak"
        exit 1
    fi
    
    # Add Flathub repository if not present
    if ! flatpak remote-list | grep -q flathub; then
        echo "Adding Flathub repository..."
        if [[ "$dry_run" == false ]]; then
            flatpak remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
        fi
    fi
    
    # Build list of refs to install
    local refs_to_install=()
    
    if [[ "$skip_steam" == false ]]; then
        refs_to_install+=("com.valvesoftware.Steam")
    fi
    if [[ "$skip_lutris" == false ]]; then
        refs_to_install+=("net.lutris.Lutris")
    fi
    if [[ "$skip_wine" == false ]]; then
        refs_to_install+=("org.winehq.Wine")
    fi
    if [[ "$skip_proton" == false ]]; then
        refs_to_install+=("org.freedesktop.Platform.VulkanLayer.ProtonGE")
    fi
    if [[ "$skip_gamemode" == false ]]; then
        refs_to_install+=("com.feralinteractive.GameMode")
    fi
    if [[ "$skip_mangohud" == false ]]; then
        refs_to_install+=("org.freedesktop.Platform.VulkanLayer.MangoHud")
    fi
    if [[ "$skip_eac" == false ]]; then
        refs_to_install+=("com.valvesoftware.Steam.UdevRules")
    fi
    if [[ "$skip_dxvk" == false ]]; then
        refs_to_install+=("org.freedesktop.Platform.VulkanLayer.dxvk")
    fi
    if [[ "$skip_vkd3d" == false ]]; then
        refs_to_install+=("org.freedesktop.Platform.VulkanLayer.VKD3D-Proton")
    fi
    if [[ "$skip_mesa" == false ]]; then
        refs_to_install+=("org.freedesktop.Platform.GL.default")
    fi
    if [[ "$skip_zink" == false ]]; then
        refs_to_install+=("org.freedesktop.Platform.GL32.default")
    fi
    if [[ "$skip_battleye" == false ]]; then
        refs_to_install+=("org.freedesktop.Platform.VulkanLayer.BattlEye")
    fi
    if [[ "$skip_portal" == false ]]; then
        refs_to_install+=("org.freedesktop.portal.Desktop")
    fi
    if [[ "$skip_cpupower" == false ]]; then
        refs_to_install+=("org.freedesktop.Platform.CPUPOWER")
    fi
    
    if [[ ${#refs_to_install[@]} -eq 0 ]]; then
        echo "No Flatpaks selected for installation."
        exit 0
    fi
    
    echo "Gaming Flatpaks to ${update_mode:+update}${update_mode:-install}:"
    for ref in "${refs_to_install[@]}"; do
        echo "  $ref"
    done
    echo ""
    
    if [[ "$dry_run" == true ]]; then
        echo "Dry run mode - no changes will be made."
        exit 0
    fi
    
    if [[ "$assume_yes" == false ]]; then
        read -p "Continue? [y/N] " -n 1 -r
        echo
        if [[ ! $REPLY =~ ^[Yy]$ ]]; then
            echo "Aborted."
            exit 0
        fi
    fi
    
    # Install/update each ref
    local failed=()
    for ref in "${refs_to_install[@]}"; do
        echo "Processing $ref..."
        if [[ "$update_mode" == true ]]; then
            if flatpak update --assumeyes "$ref"; then
                echo "  ✓ Updated $ref"
            else
                echo "  ✗ Failed to update $ref"
                failed+=("$ref")
            fi
        else
            if flatpak install --assumeyes flathub "$ref"; then
                echo "  ✓ Installed $ref"
            else
                echo "  ✗ Failed to install $ref"
                failed+=("$ref")
            fi
        fi
    done
    
    echo ""
    if [[ ${#failed[@]} -eq 0 ]]; then
        echo "All gaming Flatpaks ${update_mode:+updated}${update_mode:-installed} successfully!"
    else
        echo "Some Flatpaks failed to ${update_mode:+update}${update_mode:-install}:"
        for ref in "${failed[@]}"; do
            echo "  $ref"
        done
        exit 1
    fi
    
    echo ""
    echo "Next steps:"
    echo "  1. Restart your desktop session"
    echo "  2. Run 'flatpak run com.valvesoftware.Steam' to start Steam"
    echo "  3. Run 'flatpak run net.lutris.Lutris' to start Lutris"
    echo "  4. Configure Proton-GE in Steam: Settings > Compatibility > GE-Proton"
    echo "  5. Enable GameMode: flatpak run com.feralinteractive.GameMode"
    echo "  6. Enable MangoHud: flatpak run org.freedesktop.Platform.VulkanLayer.MangoHud"
}

main "$@"