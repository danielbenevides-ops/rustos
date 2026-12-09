#!/bin/bash
TEMPLATES_DIR=/tmp/testbuild/templates
mkdir -p "${TEMPLATES_DIR}"

create_template() {
    local pkg=$1 ver=$2 rev=$3 style=$4 desc=$5 license=$6 homepage=$7 depends=${8:-} hostmakedepends=${9:-} makedepends=${10:-} options=${11:-}
    mkdir -p "${TEMPLATES_DIR}/${pkg}"
    {
        echo "pkgname=${pkg}"
        echo "version=${ver}"
        echo "revision=${rev}"
        echo "build_style=${style}"
        echo "short_desc=\"${desc}\""
        echo "maintainer=\"Fixture Builder <fixture@rustos.local>\""
        echo "license=\"${license}\""
        echo "homepage=\"${homepage}\""
        echo "archs=\"x86_64\""
        echo "options=\"${options}\""
        [[ -n "${depends}" ]] && echo "depends=\"${depends}\""
        [[ -n "${hostmakedepends}" ]] && echo "hostmakedepends=\"${hostmakedepends}\""
        [[ -n "${makedepends}" ]] && echo "makedepends=\"${makedepends}\""
    } > "${TEMPLATES_DIR}/${pkg}/template"
}

create_template base-files 3.0.14 1 meta "Base filesystem hierarchy and essential files" "custom:public-domain" "https://github.com/void-linux/void-packages" "" "" "" "emptydirs"
echo "First template done"
cat /tmp/testbuild/templates/base-files/template
create_template base-system 1.0 1 meta "Base system metapackage" "custom:meta" "https://github.com/void-linux/void-packages" "base-files glibc musl" "" "" "emptydirs"
echo "Second template done"
cat /tmp/testbuild/templates/base-system/template
echo "All templates created successfully"