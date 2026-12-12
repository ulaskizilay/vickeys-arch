// HP Victus 16 ANSI + Numpad layout mapped to 4 physical RGB zones:
// 0 = Left, 1 = Center, 2 = Right, 3 = WASD
const KEYBOARD_ROWS = [
  [
    ["Esc", 1, 0], ["F1", 1, 0], ["F2", 1, 0], ["F3", 1, 0], ["F4", 1, 0],
    ["F5", 1, 1], ["F6", 1, 1], ["F7", 1, 1], ["F8", 1, 1], ["F9", 1, 1],
    ["F10", 1, 2], ["F11", 1, 2], ["F12", 1, 2], ["Del", 1, 2],
    ["NL", 1, 2], ["/", 1, 2], ["*", 1, 2], ["-", 1, 2]
  ],
  [
    ["`", 1, 0], ["1", 1, 0], ["2", 1, 0], ["3", 1, 0], ["4", 1, 0],
    ["5", 1, 1], ["6", 1, 1], ["7", 1, 1], ["8", 1, 1], ["9", 1, 1],
    ["0", 1, 2], ["-", 1, 2], ["=", 1, 2], ["Bksp", 2, 2],
    ["7", 1, 2], ["8", 1, 2], ["9", 1, 2]
  ],
  [
    ["Tab", 1.5, 0], ["Q", 1, 0], ["W", 1, 3], ["E", 1, 0], ["R", 1, 0],
    ["T", 1, 1], ["Y", 1, 1], ["U", 1, 1], ["I", 1, 1], ["O", 1, 2],
    ["P", 1, 2], ["[", 1, 2], ["]", 1, 2], ["\\", 1.5, 2],
    ["4", 1, 2], ["5", 1, 2], ["6", 1, 2]
  ],
  [
    ["Caps", 1.75, 0], ["A", 1, 3], ["S", 1, 3], ["D", 1, 3], ["F", 1, 0],
    ["G", 1, 1], ["H", 1, 1], ["J", 1, 1], ["K", 1, 1], ["L", 1, 2],
    [";", 1, 2], ["'", 1, 2], ["Enter", 2.25, 2],
    ["1", 1, 2], ["2", 1, 2], ["3", 1, 2]
  ],
  [
    ["Shift", 2.25, 0], ["Z", 1, 0], ["X", 1, 0], ["C", 1, 0], ["V", 1, 1],
    ["B", 1, 1], ["N", 1, 1], ["M", 1, 1], [",", 1, 2], [".", 1, 2],
    ["/", 1, 2], ["Shift", 1.75, 2], ["↑", 1, 2],
    ["0", 2, 2], [".", 1, 2]
  ],
  [
    ["Ctrl", 1.25, 0], ["Fn", 1, 0], ["Win", 1, 0], ["Alt", 1.25, 0],
    ["Space", 5.5, 1], ["Alt", 1, 2], ["Ctrl", 1, 2],
    ["←", 1, 2], ["↓", 1, 2], ["→", 1, 2],
    ["+", 1, 2], ["Ent", 2, 2]
  ]
];

const ZONE_PARAMS = [
  { name: "left", wavePos: 0.15, radialDist: 0.65, dot: document.getElementById("dot-left") },
  { name: "center", wavePos: 0.50, radialDist: 0.0, dot: document.getElementById("dot-center") },
  { name: "right", wavePos: 0.85, radialDist: 0.70, dot: document.getElementById("dot-right") },
  { name: "wasd", wavePos: 0.05, radialDist: 0.90, dot: document.getElementById("dot-wasd") }
];

const zoneElements = [[], [], [], []];
const grid = document.getElementById("kbd-grid");

KEYBOARD_ROWS.forEach((row) => {
  const rowEl = document.createElement("div");
  rowEl.className = "kbd-row";
  rowEl.style.gridTemplateColumns = row.map(([, span]) => `${span}fr`).join(" ");

  row.forEach(([label, , zoneIdx]) => {
    const key = document.createElement("div");
    key.className = zoneIdx === 3 ? "keycap wasd-accent" : "keycap";
    key.textContent = label;
    rowEl.appendChild(key);
    zoneElements[zoneIdx].push(key);
  });

  grid.appendChild(rowEl);
});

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

  ZONE_PARAMS.forEach((zone, zoneIdx) => {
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

    const [r, g, b] = rgb;
    const solid = `rgb(${r}, ${g}, ${b})`;
    const border = `rgba(${r}, ${g}, ${b}, 0.72)`;
    const glow = `0 0 12px rgba(${r}, ${g}, ${b}, 0.35), inset 0 -2px 8px rgba(${r}, ${g}, ${b}, 0.32)`;

    if (zone.dot) {
      zone.dot.style.background = solid;
      zone.dot.style.boxShadow = `0 0 8px ${solid}`;
    }

    zoneElements[zoneIdx].forEach((el) => {
      el.style.borderColor = border;
      el.style.boxShadow = glow;
    });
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
