"""Measure launch, tab switching and Records scrolling on an isolated Android install."""
import argparse
import json
import re
import subprocess
import time
import xml.etree.ElementTree as ET

TABS = (("Today", "今天"), ("Records", "记录"), ("Assets", "资产"), ("Review", "回顾"))


def number(pattern, data):
    match = re.search(pattern, data)
    if not match:
        raise SystemExit(f"Missing Android metric: {pattern}")
    return int(match[1])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--serial", required=True)
    parser.add_argument("--package", required=True)
    parser.add_argument("--cold-start", action="store_true",
                        help="Force-stop this test install before launching")
    args = parser.parse_args()
    package = args.package
    if not re.fullmatch(r"com\.naviwealth\.app(?:\.[A-Za-z0-9_]+)*", package):
        parser.error("Expected a NaviWealth package")

    def adb(*command):
        return subprocess.check_output(
            ["adb", "-s", args.serial, "exec-out", *map(str, command)],
            timeout=60, text=True,
        )

    def dock(selected=None):
        # Use accessibility bounds, never fixed display coordinates. Do not log
        # or save the hierarchy; it can include amounts and merchant names.
        deadline = time.monotonic() + 45
        while time.monotonic() < deadline:
            xml = adb("uiautomator", "dump", "/dev/tty")
            if "</hierarchy>" not in xml:
                continue
            root = ET.fromstring(xml.split("</hierarchy>")[0] + "</hierarchy>")
            buttons = {node.get("content-desc"): node for node in root.iter("node")
                       if node.get("package") == package and node.get("clickable") == "true"}
            nodes = [next((buttons[k] for k in names if k in buttons), None) for names in TABS]
            if any(node is None for node in nodes):
                continue
            if selected is not None and nodes[selected].get("selected") != "true":
                raise SystemExit(f"Tab did not switch to {TABS[selected][0]}")
            return [tuple(map(int, re.findall(r"\d+", node.get("bounds")))) for node in nodes]
        raise SystemExit("Dock unavailable. Unlock the test device and close any sheets.")

    def press(bounds, index):
        left, top, right, bottom = bounds[index]
        adb("input", "tap", (left + right) // 2, (top + bottom) // 2)
        return dock(index)

    metrics = {}
    if args.cold_start:
        started = time.monotonic()
        launch = adb("am", "start", "-S", "-W", "-n", package + "/com.naviwealth.app.MainActivity")
        metrics["android_launch_ms"] = number(r"TotalTime:\s*(\d+)", launch)
    bounds = dock()
    if args.cold_start:
        # Includes UI Automator's wait for idle and the ADB round trip.
        metrics["dock_observed_ms"] = round(1000 * (time.monotonic() - started))
    bounds = press(bounds, 0)
    adb("dumpsys", "gfxinfo", package, "reset")
    for index in (1, 2, 3, 0, 1):
        bounds = press(bounds, index)
    left, top, right, _ = bounds[1]
    x = (left + right) // 2
    for start, end in [(70, 30), (30, 70)]:
        adb("input", "swipe", x, top * start // 100, x, top * end // 100, 460)
        bounds = dock(1)
    press(bounds, 0)
    stats = adb("dumpsys", "gfxinfo", package)
    metrics["frames"] = number(r"Total frames rendered: (\d+)", stats)
    if not metrics["frames"]:
        raise SystemExit("No Android frames reported")
    metrics["janky_frames"] = number(r"Janky frames: (\d+)", stats)
    metrics["frame_p95_ms"] = number(r"95th percentile: (\d+)ms", stats)
    metrics["pss_kib"] = number(r"TOTAL PSS:\s*(\d+)", adb("dumpsys", "meminfo", package))
    print(json.dumps(metrics))


if __name__ == "__main__":
    main()
