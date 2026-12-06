/** Preserve the exact Unicode text across the host's 160-character view nodes. */
export function textParts(text: string): string[] {
  const chars = [...text];
  const parts: string[] = [];
  for (let i = 0; i < chars.length; i += 160) {
    parts.push(chars.slice(i, i + 160).join(""));
  }
  return parts;
}
