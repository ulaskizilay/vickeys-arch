const ZONES = [
  { el: document.getElementById("zone-left"), wavePos: 0.15, radialDist: 0.65 },
  { el: document.getElementById("zone-center"), wavePos: 0.50, radialDist: 0.0 },
  { el: document.getElementById("zone-right"), wavePos: 0.85, radialDist: 0.70 },
  { el: document.getElementById("zone-wasd"), wavePos: 0.05, radialDist: 0.90 }
];

const COMMANDS = {
  wave: "vickeys wave ff0055 00d4ff 7b2cbf --speed 1.4",
  radial: "vickeys radial ffffff 0055ff --speed 1.2",
  breathing: "vickeys breathing 00ffaa --secondary 0022ff",
  spectrum: "vickeys spectrum --speed 1.0",
  solid: "vickeys solid 00d4ff --brightness 100"
};

let activeMode = "wave";
const startTime = performance.now();

function lerp(a, b, t) {
  return [
    Math.round(a[0] + (b[0] - a[0]) * t),
    Math.round(a[1] + (b[1] - a[1]) * t),
    Math.round(a[2] + (b[2] - a[2]) * t)
  ];
}

function hsvToRgb(h) {
  const c = 1;
  const x = 1 - Math.abs(((h / 60) % 2) - 1);
  let r = 0, g = 0, b = 0;
  if (h < 60) [r, g, b] = [c, x, 0];
  else if (h < 120) [r, g, b] = [x, c, 0];
  else if (h < 180) [r, g, b] = [0, c, x];
  else if (h < 240) [r, g, b] = [0, x, c];
  else if (h < 300) [r, g, b] = [x, 0, c];
  else [r, g, b] = [c, 0, x];
  return [Math.round(r * 255), Math.round(g * 255), Math.round(b * 255)];
}

function sampleWave(palette, pos, t) {
  const phase = (((pos - t * 0.45) % 1) + 1) % 1;
  const scaled = phase * palette.length;
  const idx = Math.floor(scaled) % palette.length;
  const next = (idx + 1) % palette.length;
  return lerp(palette[idx], palette[next], scaled - Math.floor(scaled));
}

function render(now) {
  const t = (now - startTime) / 1000;
  const wavePalette = [[255, 0, 85], [0, 212, 255], [123, 44, 191]];

  ZONES.forEach((zone) => {
    let rgb;
    if (activeMode === "wave") {
      rgb = sampleWave(wavePalette, zone.wavePos, t);
    } else if (activeMode === "radial") {
      const angle = ((((zone.radialDist * 0.75 - t * 0.6) % 1) + 1) % 1) * Math.PI * 2;
      const mix = 0.5 - 0.5 * Math.cos(angle);
      rgb = lerp([255, 255, 255], [0, 85, 255], mix);
    } else if (activeMode === "breathing") {
      const mix = 0.5 - 0.5 * Math.cos(t * 1.4);
      rgb = lerp([0, 255, 170], [0, 34, 255], mix);
    } else if (activeMode === "spectrum") {
      rgb = hsvToRgb((t * 60) % 360);
    } else {
      rgb = [0, 212, 255];
    }

    const css = `rgb(${rgb[0]}, ${rgb[1]}, ${rgb[2]})`;
    zone.el.style.background = `linear-gradient(180deg, ${css}, rgba(${rgb[0]}, ${rgb[1]}, ${rgb[2]}, 0.55))`;
    zone.el.style.boxShadow = `0 0 22px rgba(${rgb[0]}, ${rgb[1]}, ${rgb[2]}, 0.35)`;
  });

  requestAnimationFrame(render);
}

document.querySelectorAll(".mode-btn").forEach((btn) => {
  btn.addEventListener("click", () => {
    document.querySelectorAll(".mode-btn").forEach((b) => b.classList.remove("active"));
    btn.classList.add("active");
    activeMode = btn.dataset.mode;
    document.getElementById("cmd-preview").innerHTML = `<code>${COMMANDS[activeMode]}</code>`;
  });
});

requestAnimationFrame(render);
