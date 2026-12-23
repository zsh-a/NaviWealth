import { context } from "nsh";

export type Convention = "red" | "green" | "mono";
export const ConventionContext = context<() => Convention>(() => "red");

/** Preserve the sign regardless of the overview's color convention. */
export function useMovement() {
  const mode = ConventionContext();
  return (amount: string | bigint | null) => {
    const n = BigInt(amount ?? 0);
    if (n === 0n) {
      return "muted" as const;
    }
    if (mode() === "mono") {
      return "body" as const;
    }
    return n > 0n === (mode() === "red") ? ("gain" as const) : ("loss" as const);
  };
}
