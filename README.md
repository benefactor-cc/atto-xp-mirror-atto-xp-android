# AttoXP Android

Kotlin/Android Views and JNI bridge for compiled AttoLang guest code.

**Status:** `app/` runs any `.atto` guest on real Android Views over JNI, built with `scripts/build.sh`. Release signing is not implemented. `native/AttoXPCounterView.kt` is the older hand-written counter slice.


## Scope

## Strict compiler-generated IR input

For compiler-backed Android Emulator verification, pass explicit absolute IR
paths, original compiler source/digest evidence, and a locally verified guest
SHA-256:

```sh
AXP_REQUIRE_PINNED_GUEST=1 \
AXP_GUEST_LL=/absolute/path/to/counter.ll \
AXP_GUEST_LL_SHA256=<64-lowercase-hex-SHA256> \
AXP_APP_NAME=counter AXP_ACTION=smoke bash scripts/build.sh
```

The build checks the actual IR bytes before Gradle/NDK compilation and again
afterward; missing or mismatched inputs cannot quietly revert to committed IR.
`bash tests/pinned_guest_ir.test.sh` runs adversarial admission tests without
an SDK. This is local byte verification, not an authenticated compiler or
physical-device attestation.


Main Looper-only view mutations, lifecycle rotation/resume, JNI local/global reference safety, capability and permission revocation.

## First AttoLang source

`src/android_admission.atto` — Pure admission predicates for view mutation, permissions and JNI reference lifetime.

## First acceptance milestone

Implement instrumented JNI and Android Views tests with emulator and physical-device receipts; exercise permission revocation during queueing.

## Project conventions

- Language: **AttoLang**, source extension `.atto`. Legacy `.ores` and older repository naming remain compatibility concerns outside this seed.
- Status per target, and what is not done: [STATUS.md](https://github.com/atto-xp/atto-xp-docs/blob/main/docs/STATUS.md). `.atto` files under `src/` are still pure policy references unless stated otherwise.
- Every native mutation must execute on the platform UI thread, after fresh lifecycle/ownership and relevant permission checks. Messages carry serializable values only, never native views or functions.
- Evidence classes are separate: source/host reference, ABI link, compiler-produced guest, simulator/emulator, and physical device. Zero-step CI is `NOT_EXECUTED`.

## Tracking and dependencies

See [M0 security and evidence gates](https://github.com/ores-truffle-oreslang/oreslang-platform-conformance/issues/329) and its [draft conformance contract](https://github.com/ores-truffle-oreslang/oreslang-platform-conformance/pull/330). Native and compiler work depends on existing AttoLang LLVM, Java/GraalVM, Wasm, .NET and Forge repositories; this repository does not fork a compiler. Cross-organization copying of private code is not authorized merely by linking these resources.

## Real Android Views counter component

`native/AttoXPCounterView.kt` implements an actual Android `LinearLayout`
with increment, decrement and reset buttons, bounds [-1,000,000,1,000,000],
main-Looper guard, text labels and accessibility descriptions. GitHub Actions
compiles it against an installed **Android SDK android.jar** (separate from the
fake-Looper JVM gate tests), yielding a Kotlin .jar. It is not yet packaged as
an APK, launched on an emulator, or connected to a compiled `.atto` guest.
