# Acceptance on the owner's phone

All four checks are open. Start by exporting the data before the signed upgrade. For each check, keep a private record of the build, phone, Android version, starting state, actions, observations and failures. Only evidence from the relevant device, transport or model can close a check.

## 1. Upgrade and daily use

- With two successive signed APK releases, cancel a download, retry, deny install access and retry installation. Cancel Android’s confirmation once and confirm the old build still works. Then accept and verify the new version and existing records after relaunch.

- Before replacing 0.31.72, [export and convert a backup with photos](guides/backup-restore.md). Upgrade the signed `com.naviwealth.app` in place. Check that the new database starts empty, the original files survive startup, and the converted backup restores records, photos and pending receipts without executing anything. Reinstall optional extensions, review access and verify retained data.
- Prepare a verified encrypted backup with photos before testing a clean install. Exercise both WebDAV and the Files picker/share sheet. Compare balances, holdings, prices, snapshots, conversations, memories and extensions with the source.
- Check HTTPS and TLS for each configured model protocol, quotes, FX, catalog, Garmin, WebDAV, updates and Store downloads. Obtain permission before any live model request.
- From Files, open CSV, XLSX, NWBK and NSHPKG on cold start and warm resume. Cancel each review and check that data and installed extensions are unchanged. Check a denied URI and a corrupt backup.
- Exercise keyboard placement, Back across retained pages, and shares from WeChat, Alipay, Gallery and Files on cold start and warm resume. Interrupt tasks and verify that restart never replays tools.

### Payment capture

Check each [channel](architecture/android/capture.md) with consent granted, denied, revoked and switched off. Check delivery with the activity closed, drain on resume, notification taps and review against other channels and a later statement.

- **Accessibility:** use real WeChat Pay, Alipay and JD shopping success and detail screens, including merchant-scanned codes.
- **SMS:** verify the signed install is eligible for receive-SMS permission, test supported bank formats and confirm manual sharing works without permission.
- **Notifications:** reconnect the service. Check JD Finance and JD shopping Baitiao purchases against card purchases, repayments, refunds and limit reminders. Check actual deductions, renewals, transit and payment-code notices, observed-time labels and rejection of reminders, refunds and unsupported notices.
- **Automatic posting:** verify the separate switch starts off. Teach an account and merchant category. Of a new matching payment, an unknown merchant and a possible duplicate, only the first should post. Undo returns it to review without posting again on resume. Disabling the switch or restoring a backup stops automatic writes.

### Reminders

Turn on a fixed-time reminder and one that depends on a record, then swipe the app away. Check delivery with and without the exact-alarm grant, overnight in Doze, after a restart and with the manufacturer's battery saver on. Check each notification button, the locked-screen text and that recording the missing item cancels tonight's notice.

## 2. Weighing and reconnection

Use the installed `afu-wl-scale` extension and [Android BLE transport](architecture/android/hardware.md). Compare weight and impedance with device readings. Repeat after reconnect and cold start with a remembered scale. Check profile initialization, denied and revoked permissions, Bluetooth off/on, backgrounding and resume. Old callbacks must not complete a new session.

Check applicability and readings of experimental Wu 2015 and Sun 2003 estimates separately from Segal.

## 3. Performance and accessibility

- Record APK size, cold start and signed module load time with bundled and installed packages. Compare memory and frame pacing across Simple, Frosted and Liquid when switching tabs and scrolling a long photo timeline through pagination and refresh. After changing the appearance, check that each tab renders on the first visit and installed extensions use the selected effect.
- Compare power, CPU, requests and wakeups while idle, screen off, refreshing quotes and using WeChat or Alipay with each capture service off and on. Include callback cost, detection coverage and delay.
- Time multi-megabyte Alipay and WeChat imports through the Android picker.
- Check all four tabs and the Agent on narrow screens, in both themes, with 1.15× and 1.3× fonts and reduced motion. Test dragging a selector and scrolling vertically across it.

## 4. Recognition and model quality

Measure local receipt OCR separately on real shared images: supported fields, exact amount and reference, fallback on uncertain input, cold and warm latency, memory peak and installed size.

Run [synthetic replay](development/evaluation.md) first. With owner approval, check meal, receipt and screenshot interpretation, clarification and image attribution. Compare summaries with the source messages in multi-day conversations. Check whether Review readings explain the period using only the supplied facts.

[Earlier device measurements](https://github.com/zsh-a/NaviWealth/blob/e854b11693c91d9f5721ee73ce80c66d5ab1acbd/docs/testing/android-evidence.md) and [OCR benchmarks](https://github.com/zsh-a/NaviWealth/blob/e854b11693c91d9f5721ee73ce80c66d5ab1acbd/crates/navi-ocr/RESULTS.md) apply only to their tested builds.
