#!/bin/bash
set +e
bash /mnt/h/rustos/scripts/fixture/build_fixture.sh 2>&1
echo "Exit code: $?"