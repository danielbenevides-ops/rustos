# RustOS Linux Kernel Recipe
# Based on mainline Linux 6.6 LTS with RustOS patches

SUMMARY = "RustOS Linux Kernel"
DESCRIPTION = "Linux kernel 6.6 LTS with RustOS embedded enhancements including PREEMPT_RT, device tree overlays, and hardware support"
HOMEPAGE = "https://github.com/rustos/linux"
LICENSE = "GPL-2.0-only"
LIC_FILES_CHKSUM = "file://COPYING;md5=d7810fab7487fb0aad327b76f6b7cd6d"

# Source
SRC_URI = "git://git.kernel.org/pub/scm/linux/kernel/git/stable/linux.git;branch=linux-6.6.y;name=kernel \
           file://defconfig \
           file://defconfig-aarch64 \
           file://defconfig-arm \
           file://defconfig-riscv64 \
           file://rustos-config.fragment \
           file://realtime-config.fragment \
           file://embedded-config.fragment \
           file://0001-rustos-Add-RustOS-platform-support.patch \
           file://0002-rustos-Enable-PREEMPT_RT-support.patch \
           file://0003-rustos-Add-watchdog-support.patch \
           file://0004-rustos-Add-OTA-update-support.patch \
           "

SRCREV_kernel = "a1b2c3d4e5f6789012345678901234567890abcd"

PV = "6.6+git${SRCPV}"
PR = "r1"

S = "${WORKDIR}/git"

# Inherit kernel class
inherit kernel
inherit kernel-arch
inherit deploy

# Kernel configuration
KERNEL_CONFIG_VARIANT = "rustos"
KERNEL_DEFCONFIG = "defconfig"

# Architecture specific defconfigs
KERNEL_DEFCONFIG:aarch64 = "defconfig-aarch64"
KERNEL_DEFCONFIG:arm = "defconfig-arm"
KERNEL_DEFCONFIG:riscv64 = "defconfig-riscv64"

# Kernel classes
KERNEL_CLASSES = "kernel-fitimage kernel-devicetree kernel-modules"

# Device tree
KERNEL_DEVICETREE:qemuarm64 = "qemu-virt.dtb"
KERNEL_DEVICETREE:qemuriscv64 = "qemu-virt-riscv64.dtb"
KERNEL_DEVICETREE:raspberrypi4-64 = "bcm2711-rpi-4-b.dtb bcm2711-rpi-400.dtb bcm2711-rpi-cm4.dtb bcm2711-rpi-cm4s.dtb"
KERNEL_DEVICETREE:beaglebone = "am335x-boneblack.dtb am335x-bonegreen.dtb am335x-evm.dtb am335x-evmsk.dtb"

# Module autoload
module_autoload_rustos-gpio = "rustos-gpio"
module_autoload_rustos-i2c = "rustos-i2c"
module_autoload_rustos-spi = "rustos-spi"
module_autoload_rustos-uart = "rustos-uart"
module_autoload_rustos-pwm = "rustos-pwm"
module_autoload_rustos-adc = "rustos-adc"
module_autoload_rustos-watchdog = "rustos-watchdog"
module_autoload_softdog = "softdog"

# PREEMPT_RT
PREEMPT_RT = "1"
KERNEL_FEATURES:append = " features/realtime/realtime"

# Compile options
KBUILD_DEFCONFIG = "${KERNEL_DEFCONFIG}"

# Extra configuration fragments
KBUILD_FRAGMENTS = " \
    rustos-config.fragment \
    realtime-config.fragment \
    embedded-config.fragment \
    "

# Install
do_install:append() {
    # Install RustOS kernel headers
    install -d ${D}${includedir}/rustos
    cp -r ${S}/include/uapi/linux/rustos* ${D}${includedir}/rustos/ 2>/dev/null || true
}

# Deploy
do_deploy:append() {
    # Deploy kernel image
    install -m 0644 ${KERNEL_IMAGE} ${DEPLOYDIR}/${KERNEL_IMAGETYPE}-${MACHINE}-${PV}-${PR}
    ln -sf ${KERNEL_IMAGETYPE}-${MACHINE}-${PV}-${PR} ${DEPLOYDIR}/${KERNEL_IMAGETYPE}-${MACHINE}

    # Deploy device trees
    for dtb in ${KERNEL_DEVICETREE}; do
        install -m 0644 ${KERNEL_OUTPUT}/arch/${ARCH}/boot/dts/${dtb} ${DEPLOYDIR}/${dtb}-${MACHINE}-${PV}-${PR}
        ln -sf ${dtb}-${MACHINE}-${PV}-${PR} ${DEPLOYDIR}/${dtb}-${MACHINE}
    done

    # Deploy config
    install -m 0644 ${KERNEL_OUTPUT}/.config ${DEPLOYDIR}/config-${MACHINE}-${PV}-${PR}
    ln -sf config-${MACHINE}-${PV}-${PR} ${DEPLOYDIR}/config-${MACHINE}
}

# Packages
PACKAGES =+ "kernel-rustos-headers kernel-rustos-modules kernel-rustos-dtb"

FILES_kernel-rustos-headers = "${includedir}/rustos"
FILES_kernel-rustos-modules = "/lib/modules/${KERNEL_VERSION}/kernel/drivers/rustos*"
FILES_kernel-rustos-dtb = "/boot/*.dtb"

# Dependencies
DEPENDS = "bc kmod-native openssl-native util-linux-native flex-native bison-native"
DEPENDS:append = " ${@bb.utils.contains('DISTRO_FEATURES', 'ptest', 'kernel-module-autoload-test', '', d)}"

# Rust support in kernel
KERNEL_CC = "${CC}"
KERNEL_LD = "${LD}"
KERNEL_AR = "${AR}"
KERNEL_NM = "${NM}"
KERNEL_OBJCOPY = "${OBJCOPY}"
KERNEL_OBJDUMP = "${OBJDUMP}"
KERNEL_READELF = "${READELF}"

# Rust toolchain for kernel
RUST_TARGET = "${@d.getVar('TARGET_ARCH')}-unknown-linux-gnu"
KERNEL_RUSTFLAGS = "-C target-cpu=native -C link-arg=-Wl,-z,relro,-z,now"

# Module signing
MODULE_SIG_KEY = "certs/signing_key.pem"
MODULE_SIG_CERT = "certs/signing_key.x509"

# QA
INSANE_SKIP:${PN} = "dev-so"
INSANE_SKIP:kernel-rustos-modules = "dev-so"

# Python function to set kernel version
python () {
    if d.getVar('KERNEL_VERSION') is None:
        raise bb.parse.SkipRecipe("KERNEL_VERSION not set")
}