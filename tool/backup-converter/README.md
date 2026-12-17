# Upgrade a NaviWealth 0.31.72 backup

Before replacing the app, export a backup **with photos** from 0.31.72. Resolve pending legacy proposals and unparsed statements first. Keep the original backup until you have verified the restored records.

1. Open the [backup converter](https://zsh-a.github.io/NaviWealth/convert/) in a recent browser. To disconnect first, select **Save offline**, open the downloaded HTML file and turn off networking.
2. Select the original `.nwbk` file, enter its passphrase and choose **Convert and download**. The browser processes it locally in a dedicated worker. If the download is blocked, choose **Download again**.
3. Check the counts. In the new app, choose **Settings → Storage & backup → Restore from file** and select the new `-1.0.0.nwbk` file. Review the preview before replacing the data. The passphrase stays the same.

The converter migrates NWBK 2 / schema 67 to NWBK 4 / schema 1. For existing NWBK 3 / schema 1 files it only replaces the encryption envelope. The following exclusions apply to the schema 67 migration. Installed code, grants, device connection state and the old preference-based monthly budget do not migrate. Reinstall extensions and review their access. If a large backup runs out of memory, use a computer with more free memory. Both interfaces process the entire file in memory.

## Build or run locally

Use Node.js 24 or later. From the repository root:

```sh
npm ci --prefix tool/backup-converter --ignore-scripts
npm --prefix tool/backup-converter run build
```

Open `tool/backup-converter/dist/convert/index.html` directly. It contains the worker, SQL schemas, Wasm binaries and licenses. No server or external CDN is required.

For a terminal conversion, use absolute paths and a new output filename:

```sh
node tool/backup-converter/src/cli.ts /path/old.nwbk /path/new.nwbk
```

The CLI prompts without echoing the passphrase and refuses to overwrite files. Both entry points use [the same converter](src/convert.ts). The source database is read-only, migration uses the app’s [current SQL](src/schema.ts), and the new backup is decrypted and compared to the migrated bundle before being offered for download.

## Check before publishing

- `./tool/check.sh --ci converter` checks TypeScript, tests conversion, builds the page and restores the converted synthetic backup with the Rust client.
- `CHROME_BIN=/usr/bin/chromium npm --prefix tool/backup-converter run browser` exercises the hosted route and its standalone download without network access during conversion. Set the executable path for your browser.
- Follow [Pages deployment](../../docs/development/release.md#backup-converter-on-github-pages) to publish independently of the APK.
