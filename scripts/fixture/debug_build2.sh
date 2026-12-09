#!/bin/bash
source /mnt/h/rustos/scripts/fixture/build_fixture.sh
set +e
setup_dirs
create_all_templates
echo "After create_all_templates: $?"
build_all_packages
echo "After build_all_packages: $?"