"""Measure launch, tab switching, Records scrolling and Review on an isolated Android install."""
import argparse
import csv
import json
import re
from statistics import median
import subprocess
import threading
import time
import xml.etree.ElementTree as ET

TABS = (("Today", "今天"), ("Records", "记录"), ("Assets", "资产"), ("Review", "回顾"))

PERIODS = (("Period: Week", "期间: 周"), ("Period: Month", "期间: 月"))
READY = ("Quick expense", "快捷支出", "Expense", "记支出")


def number(pattern, data):
    match = re.search(pattern, data)
    if not match:
        raise SystemExit(f"Missing Android metric: {pattern}")
    return int(match[1])


def frame_stages(stats):
    """Measure pipeline intervals on the recent frames retained by Android."""
    stages = {"input_to_sync": [], "sync_to_draw": [], "draw_to_swap": []}
    for window in stats.split("---PROFILEDATA---")[1::2]:
        for row in csv.DictReader(window.strip().splitlines()):
            if row["Flags"] != "0":
                continue
            start = int(row["HandleInputStart"])
            sync = int(row["SyncQueued"])
            draw = int(row["IssueDrawCommandsStart"])
            swap = int(row["SwapBuffers"])
            if not 0 < start <= sync <= draw <= swap <= int(row["FrameCompleted"]):
                continue
            stages["input_to_sync"].append((sync - start) / 1_000_000)
            stages["sync_to_draw"].append((draw - sync) / 1_000_000)
            stages["draw_to_swap"].append((swap - draw) / 1_000_000)
    count = len(stages["input_to_sync"])
    result = {"samples": count}
    if count:
        for name, values in stages.items():
            result[name] = {
                "p50_ms": round(median(values), 2),
                "p95_ms": round(sorted(values)[(95 * count - 1) // 100], 2),
            }
    return result


def nsh_frames(lines):
    """Keep only numeric NSH samples; logs may include private application text."""
    samples = []
    for line in lines:
        match = re.search(r"\bfps (\d+)/(\d+) frame ", line)
        if not match:
            continue
        sample = {"fps": int(match[1]), "refresh_hz": int(match[2])}
        for phase, values in re.findall(
            r"\b(frame|gap|tick|drain|scroll|js|core) (\d+(?:\.\d+)?(?:/\d+(?:\.\d+)?){3})", line
        ):
            sample[phase + "_p95_ms"] = float(values.split("/")[2])
        if "frame_p95_ms" in sample:
            samples.append(sample)
    if not samples:
        raise SystemExit("No NSH frame samples. Run nsh test --target android --fps -v.")
    return {"nsh_samples": samples}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--nsh-log", type=argparse.FileType("r"),
                        help="Read NSH --fps output instead of driving the device")
    parser.add_argument("--serial")
    parser.add_argument("--package")
    parser.add_argument("--cold-start", action="store_true",
                        help="Force-stop this test install before launching")
    parser.add_argument("--sample-pss", action="store_true",
                        help="Sample memory during navigation in a separate run; adds overhead")
    args = parser.parse_args()
    if args.nsh_log:
        if args.serial or args.package or args.sample_pss or args.cold_start:
            parser.error("--nsh-log is a separate measurement from device sampling")
        print(json.dumps(nsh_frames(args.nsh_log)))
        return
    if not args.serial or not args.package:
        parser.error("Device sampling requires --serial and --package")
    package = args.package
    if package == "com.longbridge.nsh.host":
        if args.cold_start:
            parser.error("Cold start requires an app-owned installation")
    elif not re.fullmatch(r"com\.naviwealth\.app(?:\.[A-Za-z0-9_]+)*", package):
        parser.error("Expected a NaviWealth package")

    def adb(*command):
        return subprocess.check_output(
            ["adb", "-s", args.serial, "exec-out", *map(str, command)],
            timeout=60, text=True,
        )

    def screen(selected, ready=False):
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
                for names in TABS + PERIODS + (READY,):
                    if label in names and node.get("enabled") == "true":
                        controls[names] = (bounds, node.get("selected") == "true")
            if not all(names in controls for names in TABS):
                continue
            if ready and READY not in controls:
                continue
            if selected and not controls.get(selected, (None, False))[1]:
                raise SystemExit(f"Control not selected: {selected[0]}")
            return controls, geometry
        if ready:
            raise SystemExit("Quick expense unavailable. Use the bundled Today page at the top.")
        raise SystemExit("Dock unavailable. Unlock the test device and close any sheets.")

    def press(controls, target):
        left, top, right, bottom = controls[target][0]
        adb("input", "tap", (left + right) // 2, (top + bottom) // 2)
        return screen(target)

    def start():
        adb("dumpsys", "gfxinfo", package, "reset")

    def finish(name):
        stats = adb("dumpsys", "gfxinfo", package, "framestats")
        frames = number(r"Total frames rendered: (\d+)", stats)
        if not frames:
            raise SystemExit(f"No Android frames reported for {name}")
        janky = number(r"Janky frames: (\d+)", stats)
        scenarios[name] = {
            "frames": frames,
            "janky_frames": janky,
            "janky_percent": round(100 * janky / frames, 2),
            "stages": frame_stages(stats),
            "frame_p95_ms": number(r"95th percentile: (\d+)ms", stats),
        }

    def pss():
        return number(r"TOTAL PSS:\s*(\d+)", adb("dumpsys", "meminfo", package))

    memory = []
    stop = threading.Event()

    def sample_memory():
        try:
            while not stop.is_set():
                memory.append(pss())
                stop.wait(1)
        except (OSError, SystemExit, subprocess.SubprocessError):
            # Even the final in-flight sample must succeed.
            memory.clear()

    metrics = {
        "package": package,
        "android_api": int(adb("getprop", "ro.build.version.sdk").strip()),
        "emulator": adb("getprop", "ro.kernel.qemu").strip() == "1",
    }
    if args.cold_start:
        started = time.monotonic()
        launch = adb("am", "start", "-S", "-W", "-n", package + "/com.naviwealth.app.MainActivity")
        metrics["android_launch_ms"] = number(r"TotalTime:\s*(\d+)", launch)
    controls, _ = screen(None)
    if args.cold_start:
        # Includes UI Automator's wait for idle and the ADB round trip.
        metrics["dock_observed_ms"] = round(1000 * (time.monotonic() - started))
        if READY not in controls:
            controls, _ = screen(TABS[0], ready=True)
        metrics["today_action_observed_ms"] = round(1000 * (time.monotonic() - started))
    controls, _ = press(controls, TABS[0])
    if args.sample_pss:
        sampler = threading.Thread(target=sample_memory, daemon=True)
        sampler.start()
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
    if args.sample_pss:
        stop.set()
        sampler.join()
        if not memory:
            raise SystemExit("Navigation memory samples incomplete")
        metrics["navigation_pss_kib"] = {
            "samples": len(memory), "median": median(memory), "max_observed": max(memory)
        }
    metrics["pss_kib"] = pss()
    print(json.dumps(metrics))


if __name__ == "__main__":
    main()
