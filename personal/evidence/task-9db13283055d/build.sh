#!/bin/bash
set -euo pipefail
src=$1
out=$2
assets=/tmp/pawko-nsh-v08-100
mkdir -m 777 "$out"
"$PAWKO_LIVE_DOCKER" run --rm --pull=never --network none --read-only \
  --cap-drop ALL --security-opt no-new-privileges --pids-limit 64 --memory 1g --cpus 2 \
  --user 65534:65534 --tmpfs /tmp:rw,nosuid,nodev,size=256m \
  --mount "type=bind,src=$assets/linux/nsh,dst=/tool,readonly" \
  --mount "type=bind,src=$assets/typescript-linux-arm64,dst=/compiler,readonly" \
  --mount "type=bind,src=$src,dst=/input,readonly" \
  --mount "type=bind,src=$out,dst=/output" \
  --env HOME=/tmp --env XDG_CACHE_HOME=/tmp/cache --env NSH_TSC=/compiler/package/lib/tsc \
  bbf0c3acf77c22871590aa7e904b993b20c780696ecf5aa7c04ca1fc0ed1496d /bin/sh -ec '
    for tool in java javaw javac jar jpackage jlink javap javadoc gradle gradlew kotlinc kotlin mvn ant; do
        if command -v "$tool"; then exit 1; fi
    done
    test ! -e /usr/lib/jvm
    /tool/bin/nsh --version
    if command -v ldd >/dev/null; then ldd /tool/bin/nsh; fi
    cp -R /input /tmp/app
    for stage in check build; do
        if [ "$stage" = build ]; then set -- -o /output/build; else set --; fi
        /tool/bin/nsh "$stage" /tmp/app --offline "$@" &
        nsh_pid=$!
        printf "NSH_PROCESS stage=%s pid=%s\n" "$stage" "$nsh_pid"
        wait "$nsh_pid"
    done
    test -z "$(find /output -type f \( -name "*.jar" -o -name "*.class" -o -name "*.jmod" \) -print -quit)"
'
shasum -a 256 "$src/App.tsx" "$out/build/"{bundle.js,capabilities.json}
