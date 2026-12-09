#!/bin/bash
source /mnt/h/rustos/scripts/fixture/build_fixture.sh
set +e
main
echo "main returned: $?"