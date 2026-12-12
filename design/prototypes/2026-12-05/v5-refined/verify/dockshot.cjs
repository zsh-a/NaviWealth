const { chromium, protoDir } = require('./lib.cjs');
const D = require('./lib.cjs').dirArg();
(async () => { const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1760, height: 1115 }, deviceScaleFactor: 2 });
  for (const t of ['dark', 'light']) {
    await p.goto(`file://${D}/index.html?mode=overview&theme=${t}`); await p.waitForTimeout(500);
    await p.locator('#phone-assets .dock').screenshot({ path: `${D}/dock-${t}.png` });
    await p.click('#phone-assets .nav-item[data-page="review"]'); await p.waitForTimeout(160);
    await p.locator('#phone-assets .dock').screenshot({ path: `${D}/dock-${t}-sliding.png` });
  }
  // label contrast on the glass, measured against the rendered bar
  await b.close(); })();
