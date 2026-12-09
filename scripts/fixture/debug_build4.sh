#!/bin/bash
source /mnt/h/rustos/scripts/fixture/build_fixture.sh
set +e
setup_dirs
create_all_templates
build_all_packages
create_repo_metadata
echo "Files in PKGDESTDIR:"
ls -la "${PKGDESTDIR}/"
echo "---"
echo "Files in REPO_DIR:"
ls -la "${REPO_DIR}/"