#!/bin/bash
source /mnt/h/rustos/scripts/fixture/build_fixture.sh
set +e
create_all_templates
echo "create_all_templates returned: $?"
ls -la /tmp/xbps-fixture-build/templates/