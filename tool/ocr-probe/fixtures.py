#!/usr/bin/env python3
"""Generate a deterministic, synthetic receipt corpus (no personal data)."""
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parent
OUT = ROOT / "out"
IMAGES = OUT / "fixtures"
FONT = os.environ.get("OCR_PROBE_FONT") or subprocess.check_output(
    ["fc-match", "-f", "%{file}", "Source Han Sans CN:style=Regular"], text=True
)


def receipt(provider, amount, ref, *, status="支付成功", date="2026-12-08 12:10:03"):
    heading, ref_label = ("微信支付", "交易单号") if provider == "wechat" else ("支付宝", "交易订单号")
    return [heading, "交易类型：商户消费", f"交易状态：{status}", f"支付时间：{date}",
            f"实付金额：{amount}", f"{ref_label}：{ref}", "交易对方：示例餐厅", "支付方式：零钱"]


def expected(provider, minor, ref, date="2026-12-08T12:10:03"):
    return {"source": provider, "amount_minor": str(-minor), "reference": ref, "date": date,
            "kind": "expense", "currency": "CNY", "payee": "示例餐厅", "payment_method": "零钱",
            "provider_type": "商户消费"}


def render(name, rows, *, dark=False, transform=(), suffix="png"):
    height = max(860, 150 + len(rows) * 62)
    bg, fg = ("#111820", "#e9edf2") if dark else ("#ffffff", "#20262e")
    cmd = ["magick", "-size", f"736x{height}", f"xc:{bg}", "-font", FONT, "-gravity", "NorthWest", "-fill", fg]
    ground_truth = []
    for i, row in enumerate(rows):
        y = 55 if i == 0 else 130 + (i - 1) * 62
        cmd.extend(["-pointsize", "45" if i == 0 else "30"])
        if isinstance(row, tuple):
            label, value = row
            cmd.extend(["-annotate", f"+48+{y}", label, "-annotate", f"+292+{y}", value])
            ground_truth.extend([label, value])
        else:
            cmd.extend(["-annotate", f"+48+{y}", row])
            ground_truth.append(row)
    path = IMAGES / f"{name}.{suffix}"
    subprocess.run([*cmd, *transform, "-depth", "8", "+repage", str(path)], check=True)
    return path.name, ground_truth


def main():
    IMAGES.mkdir(parents=True, exist_ok=True)
    fixtures = []

    def add(name, rows, truth, **options):
        file, lines = render(name, rows, **options)
        fixtures.append({"file": file, "lines": lines, "expected": truth})

    base = receipt("wechat", "¥38.50", "example-001")
    add("01-wechat-clear", base, expected("wechat", 3850, "example-001"))
    split = [base[0], *[part for row in base[1:] for part in row.split("：", 1)]]
    add("02-wechat-split", split, expected("wechat", 3850, "example-001"))
    ref = "2026121012345678901234567890"
    add("03-alipay-dark", receipt("alipay", "¥0.01", ref), expected("alipay", 1, ref), dark=True)
    add("04-alipay-large", receipt("alipay", "￥1234.56", "AL20261210-98765"),
        expected("alipay", 123456, "AL20261210-98765"))
    cols = receipt("wechat", "¥102.08", "wx20261210-0007")
    add("05-wechat-columns", [cols[0], *[tuple(row.split("：", 1)) for row in cols[1:]]],
        expected("wechat", 10208, "wx20261210-0007"))
    add("06-alipay-lowres", receipt("alipay", "¥9.90", "alipay-006"), expected("alipay", 990, "alipay-006"),
        transform=("-resize", "60%", "-quality", "70"), suffix="jpg")
    add("07-wechat-rotated", receipt("wechat", "¥88.88", "wx-rotated-007"),
        expected("wechat", 8888, "wx-rotated-007"), transform=("-background", "white", "-rotate", "3"))

    add("08-missing-reference", [row for row in base if not row.startswith("交易单号")], None)
    add("09-failed-payment", receipt("alipay", "¥30.00", "alipay-failed", status="支付失败"), None)
    add("10-duplicate-amount", [*base, "实付金额：¥12.00"], None)
    add("11-unrelated", ["购物清单", "牛奶：2盒", "面包：1袋", "单价：¥18.00", "日期：2026-12-08", "电话：12345678"], None)
    add("12-malformed-amount", receipt("wechat", "¥38.5O", "wx-invalid-012"), None)
    (OUT / "fixtures.json").write_text(json.dumps(fixtures, ensure_ascii=False, indent=2) + "\n")
    print(f"Generated {len(fixtures)} synthetic images in {IMAGES} with {FONT}")


if __name__ == "__main__":
    main()
