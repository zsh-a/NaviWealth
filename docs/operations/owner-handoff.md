# Verify the off-device archive

This one-time owner task is still open. The [source archive](https://github.com/zsh-a/NaviWealth/tree/flutter-final) does not contain the owner's data.

1. Keep two copies of the final Flutter backup.
2. Export Cloudflare D1 with `npx wrangler d1 export naviwealth --remote --output=d1-archive.sql` (database `77b6d007-be46-432a-a0f6-8c74e3124997`).
3. Verify the archive before removing the `naviwealth-backend` Worker or D1 database. Keep exports outside the repository.
