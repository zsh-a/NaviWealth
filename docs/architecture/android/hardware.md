# Foreground Bluetooth LE

[Android host and build](../../../apps/nsh-client/android/README.md) · [Device acceptance](../../acceptance.md)

## Hardware contract

The app-owned bridge registers before extension pages load. The native
`Hardware` service checks the installed revision, active scope, foreground
lifecycle, granted `use-ble` permission, and declared GATT profile. It issues
one session lease at a time; trusted application code binds the Android
transport with a private token not returned to the extension. The platform
checks that token on each operation.

- `ble.status` returns availability, Bluetooth state and permission state.
- `ble.scan.start` receives the leased session ID, reviewed service UUID
  and optional name prefixes, and timeout (1–30 seconds). It requests device
  permission after an owner action. Discovery is filtered by the service UUID
  or a reviewed name prefix. `ble.scan.stop` cancels scanning.
- `ble.connect` receives the leased session, address and reviewed service,
  write and notify characteristic UUIDs. It resolves only after GATT discovery
  and notification subscription for those identities.
- `ble.disconnect` cancels permission continuations, scanning and connection.
- `ble.write` queues a single 1–512-byte base64-encoded GATT write against
  the reviewed characteristic. It prefers Write Without Response when
  available, falling back to Write Request. ATT limits still apply; the
  bridge does not fragment protocol bytes. It resolves on the write callback,
  with at most 16 pending writes and an 8-second per-write deadline.

Events always carry the session ID. Device events include address, name,
RSSI, manufacturer data (decimal company-id keys to base64 bytes), advertised
service UUIDs and service data (UUID keys to base64 bytes). Notifications
include the leased service and characteristic UUID and base64 data.
Connection events report `connecting`, `ready`, `disconnected` or
`scan_stopped`; errors have bounded code and message. The native receiver
rejects events from stale leases. Extension code still validates device
identity and packet format; a matching name or service alone does not prove
a valid measurement.

The host supports Android 8+ with foreground location permission and, on
Android 12+, Nearby devices permissions. Precise location and system Location
must be enabled for scanning: the `neverForLocation` assertion filtered this
AFU-WL-TZ-A1's advertisements on the tested phone. The app does not read
location coordinates. It never requests background
location, advertises, bonds automatically or starts a background service.
Cancellation, backgrounding, destruction and Bluetooth-off close the current
session; generation fences reject late callbacks. Permission dialogs that
complete after cancellation cannot resume an old measurement.

## AFU-WL measurements

The [extension](../../../extensions/afu-wl-scale/) checks the identity in service data. On AFU-WL-TZ-A1, initialize the clock (DF/08) and then send the current profile (D0) with impedance enabled. Both writes must succeed on every connection before readiness. A live weight (D5) and impedance (D6) can produce measurement evidence; history frames (D8) never create drafts. The host validates the evidence before asking the owner to save. See the [live protocol reference](https://github.com/bugwz/ScaleMe/blob/81ab69c53fe3c8b057449498f82b8e68cfb5a421/ScaleMe/Infrastructure/Bluetooth/Protocols/Wolai/WolaiAFUScaleAdapter.swift).
