# N08 activation investigation: incomplete, default remains closed

Base `0a49955`. This task did not complete actual activation or demonstrate cross-process reconciliation. The application source is unchanged from that base; the unmerged, non-executable [prototype patch](incomplete-prototype.patch) is preserved only for review and must not be applied as a finished implementation.

The prototype compiled with `experimental-build-activation` and its ordinary library tests reported 17 passed and 5 ignored, but none exercised its new activation, protected reopen or startup paths. Review found that the normal reopening path did not consult an independent Head, so an experimentally committed candidate could be loaded despite an unconfirmed Head. The prototype attempted a separate Head-checked reopen/start and a SQLite operation marker, but these have not been validated against real signing, real HeadStore, process crashes, or an actual NSH view. An earlier ordering in the prototype also reverified the old floor after `accept` had advanced it; that ordering was changed without an end-to-end regression. The trust store is outside SQLite, so interruption between its update and SQLite commit needs a proven fail-closed reconciliation and must never be treated as a clean rollback.

The existing default recovery entry continues to reject conversation candidates; no experimental entry is compiled in this committed result. The prior successful test-signing and lost-builder-receipt evidence is [task e8](../task-e8f0e3bf2ca3/RESULTS.md); its activation counter is simulated and is not a real activation. There is no new real activation, protected startup, NSH new-control reading, post-commit receipt-loss test, or verification of no duplicate signing or activation in this task. No external dependency was shown to prevent the isolated experiment; the missing work is implementing and validating the same-lock Head-backed reopening and actual multi-process transaction scenarios.

The unchanged default library tests were run with denied IP networking and denied Java-family process execution: [output](default-tests.txt), 17 passed, 5 ignored. The ignored tests require signed fixtures, so this is neither the requested acceptance test nor a complete test suite. Reproduce with the existing offline Cargo cache:

```sh
cd /tmp/pawko-task-4fa6a0097dd9
env CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo CARGO_TARGET_DIR=/tmp/pawko-951-retest CARGO_INCREMENTAL=0 RUSTC=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc PATH=/Users/gouzi/.rustup/toolchains/stable-aarch64-apple-darwin/bin:/usr/bin:/bin:/usr/sbin:/sbin /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|gradle|kotlinc)$"))' cargo test --offline --locked --manifest-path personal/shared/Cargo.toml --lib
```

No real device, production protected storage, production signer, cross-device personal input, or production dynamic loading was used or verified. The file-backed test anchor of earlier evidence is not platform rollback protection.
