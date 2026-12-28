#!/bin/sh
printf '%s\n' 'Legacy Android or Java path is paused during native migration.' >&2
exit 1
set -eu
umask 077
work=$(mktemp -d)
trap 'rm -f "$work/tls.p12" "$work/test.crt" "$work/trust.p12"; rmdir "$work"' EXIT
PAWKO_STORE_PASSWORD=$(openssl rand -hex 18)
PAWKO_RELAY_TOKEN=$(openssl rand -hex 24)
export PAWKO_STORE_PASSWORD PAWKO_RELAY_TOKEN
keytool -genkeypair -alias local -storetype PKCS12 -keystore "$work/tls.p12" \
  -storepass:env PAWKO_STORE_PASSWORD -keyalg EC -dname CN=localhost -ext SAN=ip:127.0.0.1 -validity 1
keytool -exportcert -alias local -keystore "$work/tls.p12" -storepass:env PAWKO_STORE_PASSWORD -file "$work/test.crt"
keytool -importcert -alias local -keystore "$work/trust.p12" -storepass:env PAWKO_STORE_PASSWORD -file "$work/test.crt" -noprompt
java -Djavax.net.ssl.trustStore="$work/trust.p12" -Djavax.net.ssl.trustStorePassword="$PAWKO_STORE_PASSWORD" \
  -cp build/classes:build/resources pawko.NetworkTest "$work/tls.p12"
