# Maintaining the documentation

Edit the page that owns the behavior. [Task routing](../agent-map.md) maps changes to code and checks. Put user actions in the Chinese guides, engineering contracts next to the implementation or under architecture, and open acceptance status in the roadmap. Keep exact types and wire limits in code.

1. Link each new guide or reference directly from [the index](../index.md). Use a relative Markdown link. When moving a page, update inbound links, including section fragments.
2. Run `node tool/check-docs.mjs --write` to regenerate `llms.txt` from that index. Commit both files together.
3. Run `./tool/check.sh --ci docs`. This checks local targets, headings, images, code paths, package lists and index coverage without contacting external sites. Review the rendered layout when changing diagrams or screenshots.

Use the Android emulator with synthetic records and a scripted model for screenshots. Capture the four tabs for the [README](../../README.md) and the matching pending card for the [Personal Agent guide](../guides/personal-agent.md) in the same locale and theme. Keep credentials and real records out of the images.

## Retired Flutter services

Owner action outside this repository; completion has not been verified. The source archive is at [`flutter-final`](https://github.com/zsh-a/NaviWealth/tree/flutter-final).

Before deleting the retired cloud setup, archive the final Flutter backup in two places. Export Cloudflare D1 (`npx wrangler d1 export naviwealth --remote --output=d1-archive.sql`, database `77b6d007-be46-432a-a0f6-8c74e3124997`, Worker `naviwealth-backend`). Verify the archive before deleting the Worker and D1.
