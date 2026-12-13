import { palette } from "naviwealth-sdk/ui";
import { Canvas } from "nsh";

// A small engraving for the unpaired state, not a data visualization.
export function Watch() {
  const colors = palette();
  return (
    <Canvas
      style={{ width: 116, height: 136 }}
      draw={(c) => {
        const { ink, canvas, accent, accentSoft, lineStrong } = colors();
        c.save();
        c.translate(58, 68);
        c.rotate(0.27);
        const disc = (r: number, fill: string) => {
          c.beginPath();
          c.arc(0, 0, r, 0, Math.PI * 2);
          c.fillStyle = fill;
          c.fill();
        };
        c.fillStyle = accentSoft;
        c.beginPath();
        c.roundRect(-21, -64, 42, 128, 9);
        c.fill();
        c.fillStyle = accent;
        for (let i = -3; i <= 3; i++) {
          c.globalAlpha = 0.23;
          c.fillRect(i * 5, -59, 1, 118);
        }
        c.globalAlpha = 1;
        for (const x of [-41, 37]) {
          c.fillStyle = ink;
          c.fillRect(x, -18, 4, 9);
          c.fillRect(x, 9, 4, 9);
        }
        disc(40, ink);
        disc(38, canvas);
        disc(36, lineStrong);
        disc(35, canvas);
        for (let i = 0; i < 60; i++) {
          const major = i % 5 === 0;
          c.fillStyle = major ? ink : lineStrong;
          c.fillRect(major ? -0.8 : -0.5, -33, major ? 1.6 : 1, major ? 4 : 2);
          c.rotate(Math.PI / 30);
        }
        disc(27, accentSoft);
        c.clip();
        c.strokeStyle = accent;
        c.lineWidth = 0.85;
        for (let y = -5; y <= 34; y += 4) {
          c.beginPath();
          c.moveTo(-29, y + 4);
          c.bezierCurveTo(-10, y + 12, 4, y - 19, 29, y - 5);
          c.stroke();
        }
        c.restore();
      }}
    />
  );
}
