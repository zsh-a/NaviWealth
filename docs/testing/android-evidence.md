# Historical Android evidence

These observations apply to the versions and transports named below. In particular, a successful measurement on the retired bridge does not verify the current [generic BLE host](../architecture/android/hardware.md) and installed extension. Use the [device checklist](device-acceptance.md) for new acceptance work.

## Host and migration history

The NSH 0.9.0 host passes debug and release JVM tests (49 each), release lint,
and unsigned arm64 assembly (2026-12-10). An initial mixed 0.9.0 migration
build upgraded the development-only `.bledev` app in place on the Android
emulator, preserving its existing records and opening Today, Settings,
diagnostic history and a correlated execution trace. Physical-device checks
remain separate.

The NSH 0.8.0 upgrade passes release lint, debug and release JVM tests and
unsigned arm64 release assembly (2026-12-03). Both the NSH-generated and
app-owned APKs declare `allowBackup="false"` and carry data extraction rules.
On the Android 16 emulator, the weight sheet kept its save action above the
keyboard and preserved the value when Back dismissed the keyboard. The
encrypted backup opened the system chooser, and cancelling it left the
last-export status unset.

The packaged NSH updater checked GitHub at launch and on a manual refresh
on the Android 16 emulator. Settings showed the installed version was up to
date and the manual refresh advanced the stored check timestamp.

Text shares reached the unsent conversation composer from a cold launch
and from a running app on the Android 16 emulator. The running app
received the second share in the same process.

The NSH 0.7.1 upgrade passes verified runtime preparation, release Kotlin/Java
compilation, both BLE session-gate JVM tests, strict release lint and complete
arm64 unsigned release APK assembly (2026-11-26). The
preparation script also rejects the previous CLI and Java SDK. System-bar
appearance follows the official standalone setup; its appearance and
configuration-change behavior still need device verification.

Kotlin compilation, unit tests and Android lint check the host without a
physical scale. Full measurement, GATT behavior, permission revocation,
suspend/resume and upgrade data retention
still require physical-device evidence, as do sharing from Alipay, WeChat,
Gallery and Files (cold start and running) and `singleTask` behavior with
notifications and the system Back.

## AFU-WL measurements on the retired bridge

For the historical AFU-WL host evidence below, the side-by-side debug APK
used its then-current `NaviScale` Logcat tag to record scan/connection timings,
GATT status, notification-frame counts and advertisement identifiers.
The D5 high bit is an unverified wire marker, not proof of a stable reading.
No addresses, profile values, measurements or packet payloads were logged.
The temporary Logcat tags have since been retired. For current Bluetooth
diagnostics, use **Settings → Data & privacy → Diagnostics & logs → Bluetooth**.
The generic bridge records permission decisions, aggregate scan counts,
notification counts and fixed connection/write outcomes in the local history;
detailed mode adds first-result/match and intermediate transport timings.
The Rust lease and Android events share a random diagnostic trace, independent
of device and session identifiers. No advertisement identifiers, addresses,
names, service UUIDs, manufacturer data or packet payloads enter the log.

2026-11-18 scan comparison: with `neverForLocation`, multiple scans received
hundreds of unrelated advertisements but no AFU-WL-TZ-A1. Removing that flag
and granting precise location revealed the target in 49 ms, at -60 dBm.
Its identity was in seven bytes of `27AC` Service Data rather than `27AC`
Manufacturer Data. The same permissions apply to debug and release.

The subsequent DF/08 session connected and subscribed in 3.0 s, received
live D5 notifications, a stable D5 at 19.0 s, and D6 impedance at 27.0 s
from connection start. The owner confirmed that weight and body composition
appeared. This verifies one foreground measurement on this phone; numerical
comparison against the scale display/reference, lifecycle and permission
revocation, and upgrade retention still require separate acceptance.

2026-11-18 physical check: direct connect, service discovery, notification
subscription, and the profile write callback succeeded in 1.0–2.4 s. In a
full 30-second measurement window, the host received four D8 history frames
at startup and no D5 live weight or D6 impedance frames. Both builds used
Write Without Response on this scale. This verifies transport setup on the
tested phone, not successful live measurement. D8 does not create a draft.

The verified `AFU-WL-TZ-A1` advertisement selects the DF/08 time
initialization documented by the
[ScaleMe live protocol](https://github.com/bugwz/ScaleMe/blob/81ab69c53fe3c8b057449498f82b8e68cfb5a421/ScaleMe/Infrastructure/Bluetooth/Protocols/Wolai/WolaiAFUScaleAdapter.swift).
2026-11-19 protocol review of the installed manufacturer's app found that
clock synchronization is followed by a user-profile write. DF/08 alone
does not carry the impedance-enable flag. Initialization now sends DF/08,
then D0 with the current profile and impedance enabled, on every connection.
Both writes must succeed before the UI reports readiness or remembers the
device. Both commands use the supplied timezone offset in quarter hours;
DF/08 no longer hardcodes UTC+8. Other verified AFU-WL models still use D0
profile/time initialization. This does not acknowledge or import D8 history,
or send a clear command.

2026-11-19 physical check of this two-command sequence: both DF/08 and D0
received successful Android write callbacks; live D5 notifications followed.
Stable D5 arrived at 21:26:26.531 and D6 at 21:26:34.183 (7.652 s later).
The owner confirmed that the scale display automatically entered impedance
measurement and the app displayed body-composition results. The resulting
draft remained available for explicit confirmation. This verifies this
phone/scale session; repeated reconnect and cold-start coverage remain
separate from this single successful measurement.
