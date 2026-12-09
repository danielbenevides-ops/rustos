#!/bin/bash
source /mnt/h/rustos/scripts/fixture/build_fixture.sh
set +e
echo "Testing setup_dirs..."
setup_dirs
echo "setup_dirs returned: $?"
echo "Testing create_all_templates..."
create_all_templates
echo "create_all_templates returned: $?"
echo "Templates dir:"
ls -la /tmp/xbps-fixture-build/templates/