const white = "#f5f6fa",
  mut = "#a8afba",
  line = "#383c44",
  blue = "#008aff",
  sky = "#4daaff",
  blk = "#0a0a0b",
  sel = "#071f3b",
  red = "#ff514b";
const defs = `<defs>
<linearGradient id="face" x1="0.25" y1="0" x2="0.66" y2="1"><stop stop-color="#343436"/><stop offset="0.48" stop-color="#222224"/><stop offset="1" stop-color="#101011"/></linearGradient>
<linearGradient id="hold" x2="0" y2="1"><stop stop-color="#129aff" stop-opacity=".34"/><stop offset="1" stop-color="#0284ff" stop-opacity="0"/></linearGradient>
<linearGradient id="navy" x2="1" y2=".25"><stop stop-color="#082b53"/><stop offset="1" stop-color="#06162a"/></linearGradient></defs>`;
let s = "",
  pages = [],
  group = "",
  off = false,
  dim = "#85878e",
  hi = blue;
function rect(x, y, w, h, c, br = 0, st = "none", sw = 1) {
  s += `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${br}" fill="${c}" stroke="${st}" stroke-width="${sw}"/>`;
}
function path(d, c, w = 1, f = "none") {
  s += `<path d="${d}" stroke="${c}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round" fill="${f}"/>`;
}
const L = (x, y, a, b, c = line, w = 1) => path(`M${x} ${y}L${a} ${b}`, c, w);
function circle(x, y, r, f, st = "none", w = 1) {
  s += `<circle cx="${x}" cy="${y}" r="${r}" fill="${f}" stroke="${st}" stroke-width="${w}"/>`;
}
function text(x, y, v, z = 16, c = white, a = "start", wt = 400) {
  s += `<text x="${x}" y="${y}" font-family="Poppins" font-size="${z}" font-weight="${wt}" text-anchor="${a}" fill="${c}">${String(v).replaceAll("&", "&amp;").replaceAll("<", "&lt;")}</text>`;
}
const mid = (x, y, v, z, c, w) => text(x, y, v, z, c, "middle", w),
  end = (x, y, v, z, c, w) => text(x, y, v, z, c, "end", w);
function icon(n, x, y, r = 20, c = white, w = 2) {
  if (!icons[n]) throw Error(n);
  s +=
    `<g transform="translate(${x - r / 2} ${y - r / 2}) scale(${r / 24})" fill="none" stroke="${c}" stroke-linejoin="round" stroke-linecap="round" stroke-width="${w}">` +
    icons[n]
      .map(
        ([t, a]) =>
          `<${t} ${Object.entries(a)
            .map(([k, v]) => k + '="' + v + '"')
            .join(" ")}/>`,
      )
      .join("") +
    "</g>";
}
function logo(x, y, k = 1) {
  [11, 22, 35, 22, 11].forEach((v, i) =>
    L(
      x + (i - 2) * 6 * k,
      y - (v * k) / 2,
      x + (i - 2) * 6 * k,
      y + (v * k) / 2,
      blue,
      3.8 * k,
    ),
  );
  text(x + 25 * k, y + 9 * k, "MicFX", 28 * k, white, "start", 700);
}
function check(x, y, v) {
  rect(x, y, 20, 20, v ? hi : "#090a0c", 3, v ? hi : "#8e9197", 1.5);
  if (v) icon("Check", x + 10, y + 10, 16, white, 3);
}
function field(
  x,
  y,
  w,
  h,
  t,
  c = white,
  size = 15,
  focus = false,
  chev = true,
) {
  rect(x, y, w, h, "#09090a", 4, focus ? blue : "#484a4e");
  text(x + (h > 36 ? 16 : 10), y + h / 2 + size * 0.35, t, size, c);
  if (chev)
    icon(
      "ChevronDown",
      x + w - (h > 36 ? 23 : 16),
      y + h / 2,
      h > 36 ? 25 : 18,
      h > 36 ? hi : c,
      2.6,
    );
}
function slide(x, y, w, val) {
  L(x, y, x + w, y, "#484c54", 5);
  L(x, y, x + val * w, y, hi, 5);
  circle(x + val * w, y, 7.7, blk, hi, 3);
}
function button(x, y, w, t, primary = false) {
  rect(
    x,
    y,
    w,
    34,
    primary ? "#006bd9" : "#202126",
    6,
    primary ? "#298cf8" : "#45464b",
  );
  mid(x + w / 2, y + 22, t, 14);
}
function toggle(x, y, v) {
  rect(x, y - 10, 37, 20, v ? "#087fe9" : "#474950", 10);
  circle(x + (v ? 27 : 10), y, 7, white);
}
function panel(x, y, w, h) {
  rect(x - 3, y + 5, w + 6, h + 3, "#030303bb", 11);
  rect(x, y, w, h, "#131416", 10, "#52555d", 1.2);
}
const cats = [
  "Equalizer",
  "Dynamics",
  "Restoration",
  "Enhancement",
  "Space",
  "Voice FX",
];
const racks = [
  [],
  [
    "Gate|Noise Gate",
    "Compression|Compressor",
    "Vocal Rider",
    "True Peak Limiter",
  ],
  [
    "Noise Control|Noise Reduction",
    "De-Esser",
    "De-Hum",
    "De-Plosive",
    "Feedback Control",
  ],
  [
    "Saturation|Tube",
    "Harmonic Exciter",
    "Vocal Presence",
    "Dynamic EQ",
    "Air",
    "Body",
  ],
  ["Reverb|Studio", "Delay|Stereo", "Modulation|Chorus", "Auto Ducking"],
  ["Character|Robot", "Pitch Shifter", "Formant Shifter"],
];
const knobSpecs = {
  Threshold: ["−18 dB", 0.54],
  Ratio: ["3:1", 0.38],
  Attack: ["10 ms", 0.22],
  Release: ["120 ms", 0.44],
  Knee: ["6 dB", 0.32],
  Makeup: ["+3 dB", 0.34],
  Mix: ["100%", 1],
  Hold: ["80 ms", 0.43],
  Reduction: ["18 dB", 0.37],
  Range: ["12 dB", 0.43],
  Target: ["−18 dB", 0.62],
  Speed: ["45%", 0.45],
  Sensitivity: ["60%", 0.6],
  Ceiling: ["−1 dBTP", 0.83],
  Gain: ["+2 dB", 0.59],
  Lookahead: ["3 ms", 0.27],
  Strength: ["45%", 0.45],
  Preserve: ["85%", 0.85],
  Frequency: ["6.5 kHz", 0.66],
  Harmonics: ["3", 0.34],
  Q: ["1.4", 0.32],
  Drive: ["25%", 0.25],
  Warmth: ["50%", 0.5],
  Bias: ["40%", 0.4],
  Tone: ["55%", 0.55],
  Amount: ["30%", 0.3],
  "Room Size": ["45%", 0.45],
  Decay: ["1.8 s", 0.41],
  "Pre-Delay": ["25 ms", 0.27],
  Damping: ["55%", 0.55],
  Brightness: ["60%", 0.6],
  Diffusion: ["75%", 0.75],
  "Time L": ["180 ms", 0.38],
  "Time R": ["270 ms", 0.56],
  Feedback: ["20%", 0.2],
  Width: ["75%", 0.75],
  Time: ["95 ms", 0.29],
  Rate: ["1.2 Hz", 0.23],
  Depth: ["35%", 0.35],
  Detune: ["9 ct", 0.42],
  Delay: ["18 ms", 0.34],
  Pitch: ["+3 st", 0.625],
  Formant: ["−2 st", 0.42],
  Crossover: ["2.5 kHz", 0.48],
  "Voice Mix": ["80%", 0.8],
  "Wet/Dry": ["18%", 0.18],
  Notches: ["3", 0.33],
  Level: ["−2 dB", 0.43],
};
function knob(x, y, k, r = 34) {
  let [name, val, amt] = k.split("~"),
    [v, q] = knobSpecs[name] || ["50%", 0.5];
  if (val) {
    v = val;
    q = +amt;
  }
  let pt = (r, a) => [x + Math.sin(a) * r, y - Math.cos(a) * r],
    angle = (p) => (p - 0.5) * Math.PI * 1.5;
  mid(x, y - r - 17, name, 14.7);
  circle(x, y + 4, r, "#000");
  circle(x, y, r, "url(#face)", "#39393b", 1.4);
  for (let j = 0; j <= 18; j++) {
    let a = angle(j / 18);
    L(...pt(r + 4, a), ...pt(r + (j % 3 === 0 ? 9 : 7), a), "#c7c9cd", 1.25);
  }
  let R = r + 0.3;
  path(
    `M${pt(R, angle(0))}A${R} ${R} 0 ${q > 2 / 3 ? 1 : 0} 1 ${pt(R, angle(q))}`,
    hi,
    4.2,
  );
  L(...pt(r * 0.5, angle(q)), ...pt(r * 0.87, angle(q)), white, 2.6);
  mid(x, y + r + 17, v, 14.5);
}
const effects = [
  [1, 1, "Compressor", "Threshold|Ratio|Attack|Release|Knee|Makeup|Mix"],
  [
    1,
    0,
    "Noise Gate",
    "Threshold~−45 dB~.35|Attack~5 ms~.14|Hold|Release|Reduction",
  ],
  [
    1,
    0,
    "Expander",
    "Threshold~−40 dB~.36|Ratio~2:1~.26|Attack|Release|Range",
    "Expander",
  ],
  [
    1,
    1,
    "Multiband Compressor",
    "Crossover|Threshold|Ratio|Attack|Release|Gain",
    "Multiband Comp.",
  ],
  [1, 2, "Vocal Rider", "Target|Speed|Sensitivity|Range"],
  [1, 3, "True Peak Limiter", "Ceiling|Gain|Lookahead|Release"],
  [2, 0, "Noise Reduction", "Strength|Reduction~12 dB~.45|Preserve"],
  [
    2,
    0,
    "AI Suppression",
    "Strength|Reduction~9 dB~.32|Preserve",
    "AI · RNNoise",
  ],
  [
    2,
    1,
    "De-Esser",
    "Frequency|Threshold~−26 dB~.42|Reduction~6 dB~.28|Attack~3 ms~.1|Release~90 ms~.34",
  ],
  [2, 2, "De-Hum", "Frequency~50 Hz~.12|Harmonics|Reduction|Q~8.0~.73"],
  [2, 3, "De-Plosive", "Sensitivity|Frequency~120 Hz~.28|Reduction~9 dB~.36"],
  [2, 4, "Feedback Suppression", "Sensitivity|Notches|Reduction~12 dB~.42"],
  [3, 0, "Tube Saturation", "Drive|Warmth|Tone|Mix~30%~.3"],
  [3, 0, "Tape Saturation", "Drive|Bias|Tone|Mix~35%~.35", "Tape"],
  [
    3,
    1,
    "Harmonic Exciter",
    "Frequency~5 kHz~.73|Amount|Harmonics|Mix~24%~.24",
  ],
  [3, 2, "Vocal Presence", "Frequency~3.2 kHz~.62|Gain~+3 dB~.65|Q"],
  [
    3,
    3,
    "Dynamic EQ",
    "Frequency~700 Hz~.42|Gain~−3 dB~.36|Q|Threshold|Attack|Release",
  ],
  [3, 4, "Air", "Frequency~12 kHz~.75|Amount"],
  [3, 5, "Body", "Frequency~180 Hz~.3|Amount~40%~.4"],
  [4, 0, "Studio Reverb", "Room Size|Decay|Pre-Delay|Damping|Mix~18%~.18"],
  [
    4,
    0,
    "Plate Reverb",
    "Decay~2.2 s~.48|Pre-Delay|Brightness|Mix~16%~.16",
    "Plate",
  ],
  [
    4,
    0,
    "Hall Reverb",
    "Room Size~75%~.75|Decay~3.1 s~.59|Diffusion|Mix~20%~.2",
    "Hall",
  ],
  [
    4,
    0,
    "Arena Reverb",
    "Room Size~90%~.9|Decay~4.8 s~.81|Pre-Delay~45 ms~.38|Mix~24%~.24",
    "Arena",
  ],
  [4, 1, "Stereo Delay", "Time L|Time R|Feedback|Width|Mix~12%~.12"],
  [4, 1, "Slapback Delay", "Time|Feedback~8%~.08|Mix~10%~.1", "Slapback"],
  [
    4,
    1,
    "Ping Pong Delay",
    "Time~240 ms~.43|Feedback|Width|Mix~12%~.12",
    "Ping Pong",
  ],
  [4, 2, "Chorus", "Rate|Depth|Feedback|Mix~20%~.2"],
  [4, 2, "Vocal Doubler", "Detune|Delay|Width|Mix~15%~.15", "Vocal Doubler"],
  [
    4,
    3,
    "Auto Ducking",
    "Threshold~−28 dB~.37|Reduction~8 dB~.33|Release~240 ms~.58",
  ],
  [5, 0, "Robot", "Rate~32 Hz~.56|Depth~60%~.6|Voice Mix"],
  [5, 1, "Pitch Shifter", "Pitch|Voice Mix"],
  [5, 2, "Formant Shifter", "Formant|Voice Mix"],
];
let factory = [
  [
    "Natural Clean",
    "Deep Clear Voice",
    "Professional VO",
    "Cinematic Narrator",
    "Commercial Voice",
    "Audiobook",
    "Warm Vocal",
    "ASMR",
  ],
  [
    "Acoustic Live",
    "Concert Hall",
    "Arena Concert",
    "Karaoke",
    "Worship Vocal",
    "Pop Vocal",
    "Jazz Lounge",
    "Studio Singing",
  ],
  [
    "Radio Professional",
    "Podcast Warm",
    "Gaming Clear",
    "Streaming",
    "Meeting",
    "News Anchor",
    "Documentary",
    "Voice Chat",
  ],
];
const settingsNames = [
  "Audio Devices",
  "Performance",
  "Recording",
  "Shortcuts & Alerts",
  "General",
];
