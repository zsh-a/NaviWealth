# Maintain the docs

Start from the task the reader needs to finish. Use Chinese for [phone instructions](../index.md) and English for engineering contracts. Keep both project home pages in step.

## Choose one home for each fact

- [Product](../product.md) defines the questions the app answers. [Acceptance](../acceptance.md) tracks the outstanding evidence.
- [Architecture](../architecture/index.md) explains ownership, failure paths and invariants. Code owns field lists, limits and wire types.
- [Development](index.md) gives runnable commands and examples. Keep package-specific setup next to the package.

Describe the current behavior. Link to versioned evidence when it affects a decision. Preserve active migration and restore requirements in the owning technical guide.

## Update navigation

Link a new page from [the documentation home](../index.md) or a section's `index.md` linked there. Use relative Markdown links. Fix inbound links, heading fragments, code references and examples when moving a page.

```sh
node tool/check-docs.mjs --write
./tool/check.sh --ci docs
```

The first command builds `llms.txt` from the navigation pages. Review it alongside the index changes. The second checks local links, anchors, images, code paths, navigation coverage and the package inventory without calling external sites.

## Refresh screenshots

Use the [Android emulator](testing.md#android-interaction-checks) with Chinese labels, dark appearance, synthetic data and scripted replies. Keep real account details, photos and keys out of the frame. Capture all four tabs on the same date. Show the editable lunch card before confirming the inferred account, and show the installed extensions in their initial state. In Settings → Appearance, capture the default Liquid effect with the system set to dark mode and the default color theme.

To reproduce the payment review images, run `nsh test --target android tests/ui/payment-duplicate-native.test.ts` from `apps/nsh-client/`. Inspect `.nsh/payment-compare.png` and `.nsh/payment-duplicate.png` before replacing `payment-compare.png` and `duplicate.png`, respectively.

Save the captures in [the README image directory](../assets/readme/). When the icon, Review or Agent changes, run `./tool/render-readme-banners.sh` with Chromium, Liberation Sans and Source Han Sans CN installed. Set `CHROME_BIN` to choose another executable. Check both [Chinese](../../README.md) and [English](../../README.en.md) renders at desktop and phone widths. Verify dates, amounts, state, labels and alternative text against the images.
