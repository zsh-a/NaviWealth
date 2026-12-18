"""Measure launch, tab switching, Records scrolling and Review on an isolated Android install."""
import argparse
import json
import re
import subprocess
import time
import xml.etree.ElementTree as ET

TABS = (("Today", "今天"), ("Records", "记录"), ("Assets", "资产"), ("Review", "回顾"))

PERIODS = (("Period: Week", "期间: 周"), ("Period: Month", "期间: 月"))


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

    def screen(selected):
        # Retain only the named controls and anonymous clickable geometry.
        # Never save the hierarchy: it can contain amounts or merchant names.
        deadline = time.monotonic() + 45
        while time.monotonic() < deadline:
            xml = adb("uiautomator", "dump", "/dev/tty")
            if "</hierarchy>" not in xml:
                continue
            root = ET.fromstring(xml.split("</hierarchy>")[0] + "</hierarchy>")
            controls = {}
            geometry = []
            for node in root.iter("node"):
                if node.get("package") != package or node.get("clickable") != "true":
                    continue
                bounds = tuple(map(int, re.findall(r"-?\d+", node.get("bounds"))))
                geometry.append(bounds)
                label = node.get("content-desc")
                for names in TABS + PERIODS:
                    if label in names:
                        controls[names] = (bounds, node.get("selected") == "true")
            if not all(names in controls for names in TABS):
                continue
            if selected and not controls.get(selected, (None, False))[1]:
                raise SystemExit(f"Control not selected: {selected[0]}")
            return controls, geometry
        raise SystemExit("Dock unavailable. Unlock the test device and close any sheets.")

    def press(controls, target):
        left, top, right, bottom = controls[target][0]
        adb("input", "tap", (left + right) // 2, (top + bottom) // 2)
        return screen(target)

    def start():
        adb("dumpsys", "gfxinfo", package, "reset")

    def finish(name):
        stats = adb("dumpsys", "gfxinfo", package)
        frames = number(r"Total frames rendered: (\d+)", stats)
        if not frames:
            raise SystemExit(f"No Android frames reported for {name}")
        janky = number(r"Janky frames: (\d+)", stats)
        scenarios[name] = {
            "frames": frames,
            "janky_frames": janky,
            "janky_percent": round(100 * janky / frames, 2),
            "frame_p95_ms": number(r"95th percentile: (\d+)ms", stats),
        }

    metrics = {}
    if args.cold_start:
        started = time.monotonic()
        launch = adb("am", "start", "-S", "-W", "-n", package + "/com.naviwealth.app.MainActivity")
        metrics["android_launch_ms"] = number(r"TotalTime:\s*(\d+)", launch)
    controls, _ = screen(None)
    if args.cold_start:
        # Includes UI Automator's wait for idle and the ADB round trip.
        metrics["dock_observed_ms"] = round(1000 * (time.monotonic() - started))
    controls, _ = press(controls, TABS[0])
    scenarios = {}
    for name in ("first_pass", "warm_tabs"):
        start()
        for tab in (*TABS[1:], TABS[0]):
            controls, _ = press(controls, tab)
        finish(name)

    controls, before = press(controls, TABS[1])
    left, top, right, _ = controls[TABS[1]][0]
    x = (left + right) // 2
    start()
    for origin, end in ((70, 30), (30, 70)):
        adb("input", "swipe", x, top * origin // 100, x, top * end // 100, 460)
        controls, after = screen(TABS[1])
        if after == before:
            raise SystemExit("Records did not move. Use a longer unfiltered timeline.")
        before = after
    finish("records_scroll")

    controls, _ = press(controls, TABS[3])
    if not all(unit in controls for unit in PERIODS):
        raise SystemExit("Review period controls unavailable")
    initial = [unit for unit in PERIODS if controls[unit][1]]
    if len(initial) != 1:
        raise SystemExit("Review must have exactly one selected period")
    start()
    other = next(unit for unit in PERIODS if unit != initial[0])
    for unit in (other, initial[0]) * 2:
        controls, _ = press(controls, unit)
    finish("review_period")
    press(controls, TABS[0])
    metrics["scenarios"] = scenarios
    metrics["pss_kib"] = number(r"TOTAL PSS:\s*(\d+)", adb("dumpsys", "meminfo", package))
    print(json.dumps(metrics))


if __name__ == "__main__":
    main()
