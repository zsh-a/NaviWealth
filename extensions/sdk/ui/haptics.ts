import { Design } from "naviwealth/native";
import { Haptics } from "nsh/mobile";

function play(emit: () => void) {
  try {
    emit();
  } catch {
    // Desktop previews and headless tests may have no haptic engine.
  }
}

export function selectionHaptic() {
  play(() => Haptics.selection());
}

export function impactHaptic() {
  play(() => Haptics.impact("light"));
}

export function outcomeHaptic(success: boolean) {
  play(() => Haptics.notification(success ? "success" : "error"));
}

/** One cue per gesture when release will commit, not a drag tick. */
export function thresholdHaptic() {
  play(() => Haptics.impact("soft"));
}

/** One limiter per control. Call only when the drag crosses a discrete value. */
export function dragHaptic() {
  let last: number | undefined;
  return () => {
    const now = Date.now();
    if (last === undefined || now - last >= 80 || now < last) {
      last = now;
      void Design.detent();
    }
  };
}
