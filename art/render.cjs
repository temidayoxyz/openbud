// Run from the repository root with @napi-rs/canvas installed.
const { createCanvas, Path2D } = require("@napi-rs/canvas");
const fs = require("node:fs");

// Stable names are stored in the existing avatar field. Keep paths in the
// 64-unit view box and leave the central eye line clear at y=34.
const shapes = {
  Pip: "M7 30 C1 21 13 11 22 13 C31 -1 48 6 48 17 C65 16 65 37 55 40 C60 55 40 64 31 53 C20 64 4 53 9 43 C2 41 1 34 7 30Z",
  Miso: "M10 39 Q8 22 12 9 Q14 5 25 18 Q32 16 39 18 Q52 5 53 11 L55 36 Q57 55 32 55 Q9 55 10 39",
  Taro: "M10 34 Q1 27 5 18 Q12 7 23 18 Q32 15 41 18 Q52 7 59 18 Q63 27 54 34 Q57 55 32 55 Q7 55 10 34",
  Nova: "M27 9 Q32 0 37 9 L43 21 L56 23 Q64 24 58 32 L49 41 L51 54 Q52 61 44 57 L32 51 L20 57 Q12 61 13 54 L15 41 L6 32 Q0 24 8 23 L21 21Z",
  Mochi:
    "M11 34 Q10 18 22 20 Q13 0 22 3 Q30 4 31 19 H34 Q39 0 46 4 Q53 7 43 21 Q55 22 54 37 Q55 55 32 55 Q9 55 11 34",
  Dew: "M8 37 Q10 25 30 5 Q32 3 35 6 Q57 27 56 39 Q55 56 32 56 Q7 56 8 37",
  Orbit:
    "M10 26 Q10 16 21 16 H43 Q54 16 54 26 V29 Q62 28 61 37 Q61 44 54 43 Q54 54 43 54 H21 Q10 54 10 43 Q2 44 3 36 Q3 28 10 29Z",
  Puff: "M14 52 C-3 52 0 31 10 30 Q7 17 21 18 C25 4 45 8 45 21 Q58 18 56 32 C68 35 61 53 51 52Z",
  Fern: "M11 28 Q5 11 20 11 Q29 10 30 20 H34 Q37 8 47 11 Q59 14 53 28 Q69 56 32 56 Q-5 56 11 28",
  Toast:
    "M13 27 C2 21 10 9 23 12 Q32 7 41 12 C56 8 62 24 51 27 L53 48 Q53 55 46 55 H18 Q11 55 11 48Z",
  Lumi: "M9 32 C9 3 55 3 55 32 L57 54 Q57 61 46 53 Q39 62 32 53 Q24 62 18 53 Q6 61 7 54Z",
  Flora:
    "M21 16 Q32 -6 43 16 Q65 11 55 32 Q70 49 47 49 Q42 67 32 55 Q18 65 16 49 Q-5 48 9 32 Q0 11 21 16",
  Pebble: "M6 41 Q9 27 21 16 Q30 8 41 16 Q55 26 58 41 Q62 55 32 55 Q2 55 6 41",
  Kite: "M12 28 L4 16 Q20 10 28 19 H36 Q44 10 60 16 L52 28 Q61 49 32 57 Q3 49 12 28",
  Ripple:
    "M10 38 Q1 33 4 28 L14 30 Q3 16 8 15 L21 21 Q32 13 43 21 L56 15 Q61 16 50 30 L60 28 Q63 33 54 38 Q55 54 32 54 Q9 54 10 38",
  Sol: "M32 4 L40 14 L52 10 L52 23 L62 30 L54 39 L57 50 L44 51 L38 60 L29 55 L18 60 L15 49 L4 46 L10 35 L2 25 L14 21 L15 9 L25 14Z",
  Bean: "M10 31 C11 11 27 3 35 14 C42 22 54 12 57 32 Q63 57 32 56 Q3 56 10 31",
  Sora: "M6 37 Q4 17 27 17 L22 7 Q35 7 37 17 L47 12 L46 21 Q59 24 57 39 Q56 55 32 55 Q6 55 6 37",
  Opal: "M9 25 L21 10 H43 L55 25 V43 L43 55 H21 L9 43Z",
  Clover:
    "M32 17 C25 -1 1 15 13 29 C-5 39 15 62 28 52 Q32 60 36 52 C51 62 68 39 51 29 C63 12 39 0 32 17",
  Fizz: "M13 27 Q1 0 24 18 Q32 0 40 18 Q63 0 51 27 Q66 53 32 56 Q-2 53 13 27",
  Acorn: "M9 30 Q9 12 32 12 Q55 12 55 30 Q55 51 32 58 Q9 51 9 30",
  Echo: "M16 23 Q3 13 3 30 Q1 51 14 46 Q19 56 32 56 Q45 56 50 46 Q63 51 61 30 Q61 13 48 23 Q32 9 16 23",
  Cosmo:
    "M8 27 Q8 18 18 18 H46 Q56 18 56 27 L60 43 Q62 54 47 54 H17 Q2 54 4 43Z",
};
const { sin, cos, exp, sqrt, pow, PI, abs, hypot } = Math;
let seed = 45;
function rand() {
  seed = (seed * 16807) % 2147483647;
  return seed / 2147483647;
}
const gauss = (x) => exp(-x * x);
const clamp = (x) => Math.min(1, Math.max(0, x));
const mix = (a, b, k) => a.map((v, i) => v + (b[i] - v) * clamp(k));
const save = (c, path) =>
  fs.writeFileSync(
    "web/public/" + path + ".webp",
    c.toBuffer("image/webp", 95),
  );
for (const [name, path] of Object.entries(shapes)) {
  const n = name === "Pip" ? 768 : 384;
  const canvas = createCanvas(n, n),
    c = canvas.getContext("2d");
  c.scale(n / 64, n / 64);
  c.fill(new Path2D(path));
  const mask = c.getImageData(0, 0, n, n);
  const height = new Float32Array(n * n);
  // Multi-scale silhouette smoothing approximates the surface of a puffed glass shell.
  for (const [radius, weight] of [
    [0.28, 0.038],
    [1, 0.09],
    [3, 0.23],
    [8, 0.47],
    [16, 0.4],
  ]) {
    const t = createCanvas(n, n).getContext("2d");
    t.filter = "blur(" + (radius * n) / 64 + "px)";
    t.drawImage(canvas, 0, 0);
    const data = t.getImageData(0, 0, n, n).data;
    for (let i = 0; i < n * n; i++)
      height[i] += (weight * data[i * 4 + 3]) / 255;
  }
  for (let i = 0; i < n * n; i++) {
    if (!mask.data[i * 4 + 3]) continue;
    const x = (i % n) / n,
      y = Math.floor(i / n) / n;
    let u = (height[i - 1] - height[i + 1]) * n * 0.105,
      v = (height[i - n] - height[i + n]) * n * 0.105;
    let l = hypot(u, v, 1),
      a = u / l,
      b = v / l,
      z = 1 / l;
    let col = mix(
      [69, 26, 208],
      [182, 153, 255],
      0.78 - y * 0.7 - 0.5 * b - 0.22 * a,
    );
    col = mix(col, [103, 84, 254], 0.8 * gauss((y - 0.62) * 6));
    col = mix(
      col,
      [234, 99, 255],
      0.86 * clamp(b + 0.28 * a) * gauss((z - 0.59) * 2),
    );
    col = mix(
      col,
      [133, 216, 255],
      0.9 * clamp(b - 0.8 * a) * gauss((z - 0.36) * 2),
    );
    col = mix(col, [255, 238, 255], 0.62 * gauss((z - 0.12) * 10));
    const light =
      gauss((b + 0.61) * 9) * gauss((a + 0.35) * 3.1) +
      0.9 * gauss((a - 0.74) * 12) * gauss((b + 0.18) * 5);
    col = mix(col, [255, 255, 255], light * 0.93);
    const sparkle = rand() > 0.997 ? rand() * 105 : 0;
    const grain = rand() * 6 - 3;
    for (let j = 0; j < 3; j++) mask.data[i * 4 + j] = col[j] + grain + sparkle;
  }
  c.putImageData(mask, 0, 0);
  c.translate(32, 33);
  c.rotate(name === "Pip" ? -0.11 : 0);
  for (const x of [-6.2, 6.2]) {
    c.shadowColor = "#32159c80";
    c.shadowOffsetY = n / 64;
    c.shadowBlur = n / 32;
    const grad = c.createLinearGradient(0, -6, 0, 6);
    grad.addColorStop(0, "#ffffff");
    grad.addColorStop(1, "#e4dfff");
    c.fillStyle = grad;
    c.beginPath();
    c.roundRect(x - 3, -6.8, 6, 12.8, 3);
    c.fill();
  }
  save(canvas, "buds/" + name);
  if (name === "Miso") {
    // Match the Mint swatch and tilt the whole silhouette, including its eyes.
    const mark = createCanvas(768, 768);
    const brush = mark.getContext("2d");
    brush.translate(384, 384);
    brush.rotate(-0.12);
    brush.filter = "hue-rotate(-95deg) brightness(112%)";
    brush.drawImage(canvas, -450, -450, 900, 900);
    save(mark, "openbud");
    const icon = createCanvas(1024, 1024),
      ic = icon.getContext("2d");
    ic.fillStyle = "#12101f";
    ic.beginPath();
    ic.roundRect(25, 25, 974, 974, 227);
    ic.fill();
    ic.drawImage(mark, 94, 94, 836, 836);
    fs.writeFileSync(
      process.argv[2] || "openbud-icon.png",
      icon.toBuffer("image/png"),
    );
  }
}
// Generate a continuous, noise-textured field of folded light and stars.
const w = 1600,
  h = 1400,
  sky = createCanvas(w, h),
  ctx = sky.getContext("2d"),
  pixels = ctx.createImageData(w, h);
for (let j = 0; j < h; j++)
  for (let i = 0; i < w; i++) {
    const x = i / w,
      y = j / h;
    const depth = y - 0.37 - 0.12 * sin(4 * x + 0.25) - 0.05 * sin(7 * x + 1);
    const haze = gauss(depth * 3.7);
    const ripple = 0.5 + 0.5 * sin(20 * x + 2 * cos(7 * x) + 2 * y);
    let col = mix([9, 9, 20], [48, 32, 106], gauss((y - 0.36) * 2.95));
    col = mix(
      col,
      [100, 60, 212],
      haze * (0.44 + 0.27 * ripple + 0.2 * cos(30 * x + y)),
    );
    col = mix(
      col,
      [58, 153, 244],
      gauss((x - 0.92) * 4) * gauss((depth + 0.05) * 4) * 0.85,
    );
    col = mix(
      col,
      [255, 124, 205],
      gauss((x - 0.15) * 3.8) * gauss((depth + 0.025) * 5) * 0.8,
    );
    for (let k = 0; k < 3; k++) {
      const u =
        depth +
        0.093 * k +
        0.082 * sin(5 * x + k * 0.85) +
        0.05 * cos(9 * x + 0.35 * k);
      const glow =
        gauss(u * (u > 0 ? 32 : 7)) * gauss((x - 0.21 - k * 0.3) * 3);
      col = mix(
        col,
        [226, 205, 255],
        glow * (0.19 + 0.13 * cos(36 * x + 3 * y) + 0.13 * gauss(u * 105)),
      );
    }
    const grain = (rand() + rand() - 1) * 11;
    const idx = (w * j + i) * 4;
    for (let k = 0; k < 3; k++) pixels.data[idx + k] = col[k] + grain;
    pixels.data[idx + 3] = 255;
  }
ctx.putImageData(pixels, 0, 0);
for (let i = 0; i < 1300; i++) {
  const x = rand() * w,
    y = rand() * h * 0.85,
    r = rand() ** 5 * 1.7 + 0.4;
  ctx.fillStyle = "rgba(255,255,255," + (0.2 + rand() * 0.7) + ")";
  ctx.beginPath();
  ctx.arc(x, y, r, 0, 2 * PI);
  ctx.fill();
  if (i % 55 === 0) {
    for (let k = 0; k < 2; k++) {
      ctx.save();
      ctx.translate(x, y);
      ctx.rotate((k * PI) / 2);
      ctx.beginPath();
      ctx.moveTo(0, -12);
      ctx.quadraticCurveTo(0.7, 0, 6, 0);
      ctx.quadraticCurveTo(0.7, 0, 0, 12);
      ctx.quadraticCurveTo(-0.7, 0, -6, 0);
      ctx.quadraticCurveTo(-0.7, 0, 0, -12);
      ctx.fill();
      ctx.restore();
    }
  }
}
save(sky, "veil");
