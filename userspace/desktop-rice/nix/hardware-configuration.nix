{ config, lib, pkgs, modulesPath, ... }:

{
  # ─── Hardware Configuration Template ──────────────────────────────────────
  # This is a TEMPLATE - generate your actual config with:
  #   nixos-generate-config --show-hardware-config > nix/hardware-configuration.nix
  #
  # Then replace this file with the generated output.

  imports = [ ];

  # Boot
  boot = {
    initrd = {
      availableKernelModules = [ "xhci_pci" "ahci" "nvme" "usb_storage" "sd_mod" ];
      kernelModules = [ ];
    };
    kernelModules = [ "kvm-intel" ];
    kernelParams = [ "quiet" "loglevel=3" ];
    loader = {
      systemd-boot = {
        enable = true;
        efiBootEntries = true;
      };
      efi = {
        enable = true;
        canTouchEfiVariables = true;
      };
    };
  };

  # File systems (REPLACE WITH YOUR ACTUAL PARTITIONS)
  fileSystems."/" = {
    device = "/dev/disk/by-uuid/REPLACE-WITH-YOUR-ROOT-UUID";
    fsType = "ext4";
    options = [ "rw" "relatime" ];
  };

  fileSystems."/boot" = {
    device = "/dev/disk/by-uuid/REPLACE-WITH-YOUR-EFI-UUID";
    fsType = "vfat";
    options = [ "rw" "relatime" "fmask=0022" "dmask=0022" ];
  };

  # Swap (optional - replace with your swap partition)
  # swapDevices = [
  #   { device = "/dev/disk/by-uuid/REPLACE-WITH-YOUR-SWAP-UUID"; }
  # ];

  # Network
  networking = {
    useDHCP = true;
    networkmanager = true;
  };

  # Hardware
  hardware = {
    enableRedistributableFirmware = true;
    cpu = {
      intel = {
        updateMicrocode = true;
        enableHwp = true;
      };
    };
    opengl = {
      enable = true;
      driSupport = true;
      driSupport32Bit = true;
    };
    vulkan = {
      enable = true;
      layers = [ pkgs.VulkanTools ];
    };
    nvidia = {
      modesetting.enable = true;
      nvidiaSettings = true;
      nvidiaPersistenced = true;
    };
    bluetooth.enable = true;
    pulseaudio.enable = false;  # Using PipeWire instead
    pipewire = {
      enable = true;
      alsa.enable = true;
      alsa.support32Bit = true;
      pulse.enable = true;
    };
    trackpad.enable = true;
    trackpoint.enable = true;
  };

  # Power management
  powerManagement = {
    enable = true;
    cpuFreqGovernor = "powersave";
    powertop = {
      enable = true;
      autoTune = true;
    };
  };

  # Virtualization
  virtualisation = {
    libvirtd.enable = true;
    docker.enable = true;
  };

  # Firmware
  services.fwupd.enable = true;
}