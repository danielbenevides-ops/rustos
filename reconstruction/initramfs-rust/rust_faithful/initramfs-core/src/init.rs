//! Init script generation for initramfs

use std::{
    collections::HashMap,
    path::PathBuf,
};

use crate::{Config, Error, Result, CompressionAlgorithm};

#[derive(Debug, Clone)]
pub struct InitScript {
    pub kernel_cmdline: Option<String>,
    pub root_device: Option<String>,
    pub root_fstype: Option<String>,
    pub root_flags: Option<String>,
    pub resume_device: Option<String>,
    pub resume_offset: Option<String>,
    pub luks_key: Option<String>,
    pub luks_keydev: Option<String>,
    pub luks_keypath: Option<String>,
    pub rd_luks: bool,
    pub rd_luks_uuid: Vec<String>,
    pub rd_luks_keydev_uuid: Vec<String>,
    pub rd_luks_keypath: Vec<String>,
    pub rd_md: bool,
    pub rd_md_uuid: Vec<String>,
    pub rd_dm: bool,
    pub rd_dm_uuid: Vec<String>,
    pub rd_iscsi: bool,
    pub rd_iscsi_initiator: Option<String>,
    pub rd_iscsi_target: Option<String>,
    pub rd_iscsi_address: Option<String>,
    pub rd_iscsi_port: Option<String>,
    pub rd_iscsi_username: Option<String>,
    pub rd_iscsi_password: Option<String>,
    pub rd_iscsi_username_in: Option<String>,
    pub rd_iscsi_password_in: Option<String>,
    pub rd_nfs: bool,
    pub rd_nfs_server: Option<String>,
    pub rd_nfs_path: Option<String>,
    pub rd_nfs_opts: Option<String>,
    pub rd_debug: bool,
    pub rd_shell: bool,
    pub rd_emergency_shell: bool,
    pub rd_nofsck: bool,
    pub rd_noverify: bool,
    pub rd_nofsck_fatal: bool,
    pub rd_break: Vec<String>,
    pub rd_udev_log_level: Option<String>,
    pub rd_systemd_log_level: Option<String>,
    pub rd_systemd_log_target: Option<String>,
    pub modules: Vec<String>,
    pub extra_cmdline: HashMap<String, String>,
}

impl Default for InitScript {
    fn default() -> Self {
        Self {
            kernel_cmdline: None,
            root_device: None,
            root_fstype: None,
            root_flags: None,
            resume_device: None,
            resume_offset: None,
            luks_key: None,
            luks_keydev: None,
            luks_keypath: None,
            rd_luks: false,
            rd_luks_uuid: Vec::new(),
            rd_luks_keydev_uuid: Vec::new(),
            rd_luks_keypath: Vec::new(),
            rd_md: false,
            rd_md_uuid: Vec::new(),
            rd_dm: false,
            rd_dm_uuid: Vec::new(),
            rd_iscsi: false,
            rd_iscsi_initiator: None,
            rd_iscsi_target: None,
            rd_iscsi_address: None,
            rd_iscsi_port: None,
            rd_iscsi_username: None,
            rd_iscsi_password: None,
            rd_iscsi_username_in: None,
            rd_iscsi_password_in: None,
            rd_nfs: false,
            rd_nfs_server: None,
            rd_nfs_path: None,
            rd_nfs_opts: None,
            rd_debug: false,
            rd_shell: false,
            rd_emergency_shell: false,
            rd_nofsck: false,
            rd_noverify: false,
            rd_nofsck_fatal: false,
            rd_break: Vec::new(),
            rd_udev_log_level: None,
            rd_systemd_log_level: None,
            rd_systemd_log_target: None,
            modules: Vec::new(),
            extra_cmdline: HashMap::new(),
        }
    }
}

impl InitScript {
    pub fn from_config(config: &Config) -> Self {
        let mut script = Self::default();
        
        if let Some(cmdline) = &config.kernel_cmdline {
            script.parse_cmdline(cmdline);
        }

        script
    }

    pub fn parse_cmdline(&mut self, cmdline: &str) {
        for param in cmdline.split_whitespace() {
            if let Some((key, value)) = param.split_once('=') {
                match key {
                    "root" => self.root_device = Some(value.to_string()),
                    "rootfstype" => self.root_fstype = Some(value.to_string()),
                    "rootflags" => self.root_flags = Some(value.to_string()),
                    "resume" => self.resume_device = Some(value.to_string()),
                    "resume_offset" => self.resume_offset = Some(value.to_string()),
                    "luks.key" => self.luks_key = Some(value.to_string()),
                    "luks.keydev" => self.luks_keydev = Some(value.to_string()),
                    "luks.keypath" => self.luks_keypath = Some(value.to_string()),
                    "rd.luks" => self.rd_luks = value == "1" || value == "yes",
                    "rd.luks.uuid" => self.rd_luks_uuid.push(value.to_string()),
                    "rd.luks.keydev.uuid" => self.rd_luks_keydev_uuid.push(value.to_string()),
                    "rd.luks.keypath" => self.rd_luks_keypath.push(value.to_string()),
                    "rd.md" => self.rd_md = value == "1" || value == "yes",
                    "rd.md.uuid" => self.rd_md_uuid.push(value.to_string()),
                    "rd.dm" => self.rd_dm = value == "1" || value == "yes",
                    "rd.dm.uuid" => self.rd_dm_uuid.push(value.to_string()),
                    "rd.iscsi" => self.rd_iscsi = value == "1" || value == "yes",
                    "rd.iscsi.initiator" => self.rd_iscsi_initiator = Some(value.to_string()),
                    "rd.iscsi.target" => self.rd_iscsi_target = Some(value.to_string()),
                    "rd.iscsi.address" => self.rd_iscsi_address = Some(value.to_string()),
                    "rd.iscsi.port" => self.rd_iscsi_port = Some(value.to_string()),
                    "rd.iscsi.username" => self.rd_iscsi_username = Some(value.to_string()),
                    "rd.iscsi.password" => self.rd_iscsi_password = Some(value.to_string()),
                    "rd.iscsi.username_in" => self.rd_iscsi_username_in = Some(value.to_string()),
                    "rd.iscsi.password_in" => self.rd_iscsi_password_in = Some(value.to_string()),
                    "rd.nfs" => self.rd_nfs = value == "1" || value == "yes",
                    "rd.nfs.server" => self.rd_nfs_server = Some(value.to_string()),
                    "rd.nfs.path" => self.rd_nfs_path = Some(value.to_string()),
                    "rd.nfs.opts" => self.rd_nfs_opts = Some(value.to_string()),
                    "rd.debug" => self.rd_debug = value == "1" || value == "yes",
                    "rd.shell" => self.rd_shell = value == "1" || value == "yes",
                    "rd.emergency" => self.rd_emergency_shell = value == "1" || value == "yes",
                    "rd.nofsck" => self.rd_nofsck = value == "1" || value == "yes",
                    "rd.noverify" => self.rd_noverify = value == "1" || value == "yes",
                    "rd.nofsck.fatal" => self.rd_nofsck_fatal = value == "1" || value == "yes",
                    "rd.break" => self.rd_break.push(value.to_string()),
                    "rd.udev.log_level" => self.rd_udev_log_level = Some(value.to_string()),
                    "rd.systemd.log_level" => self.rd_systemd_log_level = Some(value.to_string()),
                    "rd.systemd.log_target" => self.rd_systemd_log_target = Some(value.to_string()),
                    _ => {
                        self.extra_cmdline.insert(key.to_string(), value.to_string());
                    }
                }
            } else {
                // Boolean parameters
                match param {
                    "rd.luks" => self.rd_luks = true,
                    "rd.md" => self.rd_md = true,
                    "rd.dm" => self.rd_dm = true,
                    "rd.iscsi" => self.rd_iscsi = true,
                    "rd.nfs" => self.rd_nfs = true,
                    "rd.debug" => self.rd_debug = true,
                    "rd.shell" => self.rd_shell = true,
                    "rd.emergency" => self.rd_emergency_shell = true,
                    "rd.nofsck" => self.rd_nofsck = true,
                    "rd.noverify" => self.rd_noverify = true,
                    _ => {}
                }
            }
        }
    }

    pub fn generate_shell(&self) -> String {
        let mut script = String::new();
        
        script.push_str("#!/bin/sh\n");
        script.push_str("# initramfs init script\n");
        script.push_str("# Generated by initramfs-rust\n\n");

        script.push_str("export PATH=/usr/bin:/bin:/usr/sbin:/sbin\n\n");

        // Mount essential filesystems
        script.push_str("# Mount essential filesystems\n");
        script.push_str("mount -t proc proc /proc\n");
        script.push_str("mount -t sysfs sysfs /sys\n");
        script.push_str("mount -t devtmpfs devtmpfs /dev\n");
        script.push_str("mount -t tmpfs tmpfs /run\n\n");

        // Load kernel modules
        if !self.modules.is_empty() {
            script.push_str("# Load kernel modules\n");
            for module in &self.modules {
                script.push_str(&format!("modprobe {} 2>/dev/null || true\n", module));
            }
            script.push_str("\n");
        }

        // udev
        script.push_str("# Start udev\n");
        script.push_str("udevd --daemon\n");
        script.push_str("udevadm trigger --action=add\n");
        script.push_str("udevadm settle\n\n");

        // LUKS
        if self.rd_luks || !self.rd_luks_uuid.is_empty() {
            script.push_str("# LUKS/dm-crypt support\n");
            script.push_str("if command -v cryptsetup >/dev/null 2>&1; then\n");
            script.push_str("    for uuid in "); 
            script.push_str(&self.rd_luks_uuid.join(" "));
            script.push_str("; do\n");
            script.push_str("        cryptsetup luksOpen /dev/disk/by-uuid/$uuid luks-$uuid\n");
            script.push_str("    done\n");
            script.push_str("fi\n\n");
        }

        // MD RAID
        if self.rd_md || !self.rd_md_uuid.is_empty() {
            script.push_str("# MD RAID support\n");
            script.push_str("if command -v mdadm >/dev/null 2>&1; then\n");
            script.push_str("    mdadm --assemble --scan\n");
            script.push_str("fi\n\n");
        }

        // DM
        if self.rd_dm || !self.rd_dm_uuid.is_empty() {
            script.push_str("# Device mapper support\n");
            script.push_str("if command -v dmsetup >/dev/null 2>&1; then\n");
            script.push_str("    dmsetup mknodes\n");
            script.push_str("fi\n\n");
        }

        // iSCSI
        if self.rd_iscsi {
            script.push_str("# iSCSI support\n");
            script.push_str("if command -v iscsistart >/dev/null 2>&1; then\n");
            if let Some(target) = &self.rd_iscsi_target {
                script.push_str(&format!("    iscsistart -t {} ", target));
                if let Some(addr) = &self.rd_iscsi_address {
                    script.push_str(&format!("-a {} ", addr));
                }
                if let Some(port) = &self.rd_iscsi_port {
                    script.push_str(&format!("-p {} ", port));
                }
                if let Some(user) = &self.rd_iscsi_username {
                    script.push_str(&format!("-u {} ", user));
                }
                if let Some(pass) = &self.rd_iscsi_password {
                    script.push_str(&format!("-w {} ", pass));
                }
                script.push_str("\n");
            }
            script.push_str("fi\n\n");
        }

        // NFS
        if self.rd_nfs {
            script.push_str("# NFS support\n");
            if let (Some(server), Some(path)) = (&self.rd_nfs_server, &self.rd_nfs_path) {
                script.push_str(&format!("mount -t nfs {}:{} /sysroot ", server, path));
                if let Some(opts) = &self.rd_nfs_opts {
                    script.push_str(&format!("-o {} ", opts));
                }
                script.push_str("\n");
            }
            script.push_str("\n");
        }

        // Find and mount root
        script.push_str("# Find and mount root filesystem\n");
        script.push_str("rootdev=\"");
        if let Some(root) = &self.root_device {
            script.push_str(root);
        } else {
            script.push_str("/dev/root");
        }
        script.push_str("\"\n\n");

        script.push_str("# Resolve root device\n");
        script.push_str("case \"$rootdev\" in\n");
        script.push_str("    LABEL=*)\n");
        script.push_str("        rootdev=\"/dev/disk/by-label/${rootdev#LABEL=}\"\n");
        script.push_str("        ;;\n");
        script.push_str("    UUID=*)\n");
        script.push_str("        rootdev=\"/dev/disk/by-uuid/${rootdev#UUID=}\"\n");
        script.push_str("        ;;\n");
        script.push_str("    PARTUUID=*)\n");
        script.push_str("        rootdev=\"/dev/disk/by-partuuid/${rootdev#PARTUUID=}\"\n");
        script.push_str("        ;;\n");
        script.push_str("esac\n\n");

        script.push_str("# Wait for root device\n");
        script.push_str("for i in $(seq 1 30); do\n");
        script.push_str("    if [ -b \"$rootdev\" ]; then\n");
        script.push_str("        break\n");
        script.push_str("    fi\n");
        script.push_str("    sleep 0.1\n");
        script.push_str("done\n\n");

        script.push_str("if [ ! -b \"$rootdev\" ]; then\n");
        script.push_str("    echo \"Root device $rootdev not found\"\n");
        if self.rd_shell || self.rd_emergency_shell {
            script.push_str("    exec sh\n");
        } else {
            script.push_str("    exit 1\n");
        }
        script.push_str("fi\n\n");

        // Mount root
        script.push_str("# Mount root filesystem\n");
        script.push_str("mkdir -p /sysroot\n");
        script.push_str("mount_opts=\"");
        if let Some(flags) = &self.root_flags {
            script.push_str(flags);
        }
        script.push_str("\"\n");
        script.push_str("if [ -n \"$rootfstype\" ]; then\n");
        script.push_str("    mount -t \"$rootfstype\" -o \"$mount_opts\" \"$rootdev\" /sysroot\n");
        script.push_str("else\n");
        script.push_str("    mount -o \"$mount_opts\" \"$rootdev\" /sysroot\n");
        script.push_str("fi\n\n");

        // Cleanup
        script.push_str("# Cleanup\n");
        script.push_str("umount /proc\n");
        script.push_str("umount /sys\n");
        script.push_str("umount /dev\n");
        script.push_str("umount /run\n\n");

        // Switch root
        script.push_str("# Switch root\n");
        script.push_str("exec switch_root /sysroot /sbin/init\n");

        script
    }

    pub fn generate_rust(&self) -> String {
        // Generate a Rust-based init binary source code
        // This would be compiled separately and embedded
        let mut code = String::new();
        
        code.push_str("// Rust init binary for initramfs\n");
        code.push_str("// Generated by initramfs-rust\n\n");
        code.push_str("use std::process::Command;\n");
        code.push_str("use std::fs;\n");
        code.push_str("use std::os::unix::process::CommandExt;\n\n");
        
        code.push_str("fn main() -> Result<(), Box<dyn std::error::Error>> {\n");
        code.push_str("    // Mount essential filesystems\n");
        code.push_str("    Command::new(\"mount\").args([\"-t\", \"proc\", \"proc\", \"/proc\"]).status()?;\n");
        code.push_str("    Command::new(\"mount\").args([\"-t\", \"sysfs\", \"sysfs\", \"/sys\"]).status()?;\n");
        code.push_str("    Command::new(\"mount\").args([\"-t\", \"devtmpfs\", \"devtmpfs\", \"/dev\"]).status()?;\n");
        code.push_str("    Command::new(\"mount\").args([\"-t\", \"tmpfs\", \"tmpfs\", \"/run\"]).status()?;\n\n");

        code.push_str("    // Load kernel modules\n");
        for module in &self.modules {
            code.push_str(&format!("    Command::new(\"modprobe\").arg(\"{}\").status().ok();\n", module));
        }
        code.push_str("\n");

        code.push_str("    // Start udev\n");
        code.push_str("    Command::new(\"udevd\").arg(\"--daemon\").spawn()?;\n");
        code.push_str("    Command::new(\"udevadm\").args([\"trigger\", \"--action=add\"]).status()?;\n");
        code.push_str("    Command::new(\"udevadm\").args([\"settle\"]).status()?;\n\n");

        // Root device handling
        code.push_str("    // Resolve root device\n");
        if let Some(root) = &self.root_device {
            code.push_str(&format!("    let rootdev = \"{}\";\n", root));
        } else {
            code.push_str("    let rootdev = \"/dev/root\";\n");
        }
        code.push_str("\n");

        code.push_str("    // Wait for root device\n");
        code.push_str("    for _ in 0..300 {\n");
        code.push_str("        if std::path::Path::new(rootdev).exists() { break; }\n");
        code.push_str("        std::thread::sleep(std::time::Duration::from_millis(100));\n");
        code.push_str("    }\n\n");

        code.push_str("    // Mount root\n");
        code.push_str("    fs::create_dir_all(\"/sysroot\")?;\n");
        code.push_str("    Command::new(\"mount\").args([rootdev, \"/sysroot\"]).status()?;\n\n");

        code.push_str("    // Switch root\n");
        code.push_str("    let error = Command::new(\"switch_root\").args([\"/sysroot\", \"/sbin/init\"]).exec();\n");
        code.push_str("    Err(error.into())\n");
        code.push_str("}\n");

        code
    }
}

/// Generate init script content based on configuration
pub fn generate_init(config: &Config, kernel_cmdline: Option<&str>) -> Result<String> {
    let mut script = InitScript::from_config(config);
    
    if let Some(cmdline) = kernel_cmdline {
        script.parse_cmdline(cmdline);
    } else if let Some(cmdline) = &config.kernel_cmdline {
        script.parse_cmdline(cmdline);
    }

    // Add default modules for common hardware
    script.modules.extend([
        "virtio_blk".to_string(),
        "virtio_scsi".to_string(),
        "virtio_net".to_string(),
        "xhci_hcd".to_string(),
        "ehci_hcd".to_string(),
        "ohci_hcd".to_string(),
        "uhci_hcd".to_string(),
        "usb_storage".to_string(),
        "sd_mod".to_string(),
        "sr_mod".to_string(),
        "ata_generic".to_string(),
        "ata_piix".to_string(),
        "ahci".to_string(),
        "nvme".to_string(),
        "ext4".to_string(),
        "xfs".to_string(),
        "btrfs".to_string(),
        "vfat".to_string(),
        "dm_mod".to_string(),
        "dm_crypt".to_string(),
    ]);

    Ok(script.generate_shell())
}