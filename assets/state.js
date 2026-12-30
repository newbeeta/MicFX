"use strict";
const $ = (q) => document.getElementById(q),
  bridge = window.chrome?.webview,
  send = (cmd, value) =>
    bridge?.postMessage({ cmd, value: value === undefined ? null : value }),
  dup = (o) => JSON.parse(JSON.stringify(o)),
  limit = (v, a, b) => Math.min(b, Math.max(a, v));
const names = factory.flat(),
  opts0 = {
    compact: false,
    bypass: "000000",
    holdCode: "BracketRight",
    holdLabel: "]",
    spectrum: true,
    input: "",
    output: "",
    outputDevice: "vb",
    monitor: "",
    volume: 75,
    channel: 0,
    mode: 0,
    buffer: 512,
    bits: 24,
    dir: "",
    lang: 0,
    hot: "Ctrl + Shift + M",
    mods: 6,
    key: 77,
    alerts: true,
    clip: true,
    startup: false,
    tray: false,
    close: true,
    top: false,
    remember: true,
    power: true,
    silence: true,
    monitorBoot: false,
    confirmDelete: true,
    confirmChange: true,
    vis: 0,
  };
const voices = [
  "Natural",
  "Robot",
  "Child Voice",
  "Deep Voice",
  "Radio Broadcaster",
  "Presidential Speech",
  "Stage Vocal",
  "Telephone",
  "Walkie Talkie",
  "Megaphone",
  "Vintage Radio",
  "Monster",
  "Whisper",
];
const freq = [
  [
    63, 100, 150, 200, 250, 350, 500, 800, 1200, 2000, 3000, 4500, 6500, 10000,
    16000,
  ],
  [
    20, 25, 31.5, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630,
    800, 1000, 1250, 1600, 2000, 2500, 3150, 4000, 5000, 6300, 8000, 10000,
    12500, 16000, 20000,
  ],
];
const basic = ["Input", "Output", "Low Cut", "Clarity", "Bass Boost", "Warmth"];
const ranges = {
  Input: [-24, 24, 0.5, " dB"],
  Output: [-24, 24, 0.5, " dB"],
  "Low Cut": [0, 250, 5, " Hz"],
  Clarity: [0, 10, 0.1],
  "Bass Boost": [0, 10, 0.1],
  Threshold: [-70, 0, 0.5, " dB"],
  Ratio: [1, 20, 0.1, ":1"],
  Attack: [0.1, 100, 0.1, " ms"],
  Release: [5, 1000, 5, " ms"],
  Hold: [0, 500, 5, " ms"],
  Knee: [0, 24, 0.5, " dB"],
  Makeup: [0, 18, 0.5, " dB"],
  Gain: [-18, 18, 0.5, " dB"],
  Reduction: [0, 60, 1, " dB"],
  Range: [0, 48, 1, " dB"],
  Ceiling: [-12, 0, 0.1, " dBTP"],
  Lookahead: [0, 15, 0.1, " ms"],
  Target: [-42, -6, 1, " dB"],
  Q: [0.1, 16, 0.1],
  Harmonics: [1, 6, 1],
  Notches: [1, 3, 1],
  Frequency: [20, 20000, 1, " Hz"],
  Crossover: [400, 8000, 10, " Hz"],
  Decay: [0.1, 8, 0.1, " s"],
  "Pre-Delay": [0, 180, 1, " ms"],
  Time: [5, 900, 1, " ms"],
  "Time L": [5, 900, 1, " ms"],
  "Time R": [5, 900, 1, " ms"],
  Feedback: [0, 85, 1, "%"],
  Delay: [2, 50, 1, " ms"],
  Detune: [0, 30, 1, " ct"],
  Rate: [0.1, 80, 0.1, " Hz"],
  Pitch: [-12, 12, 0.1, " st"],
  Formant: [-12, 12, 0.1, " st"],
};
const percent = [0, 100, 1, "%"],
  br = (i) => (i >= 3 ? [0, 10, 0.1] : ranges[basic[i]]);
const keys = [
  "comp",
  "gate",
  "expander",
  "multi",
  "rider",
  "limit",
  "noise",
  "ai",
  "ess",
  "hum",
  "plosive",
  "feedback",
  "tube",
  "tape",
  "excite",
  "presence",
  "dynamic",
  "air",
  "body",
  "room",
  "room",
  "room",
  "room",
  "delay",
  "delay",
  "delay",
  "mod",
  "mod",
  "duck",
  "voice",
  "pitch",
  "formant",
];
const schema = effects.map(([t, i, label, str, choice], id) => ({
  t,
  i,
  label,
  id,
  choice: choice || label,
  slot: t * 10 + i,
  params: str.split("|").map((k) => {
    let [n, v] = k.split("~");
    v = v || knobSpecs[n][0];
    let r =
      n === "Frequency" && id === 9
        ? [50, 60, 10, " Hz"]
        : ranges[n] || percent;
    return {
      n,
      r,
      def: parseFloat(v.replace("−", "-")) * (v.includes("kHz") ? 1000 : 1),
    };
  }),
}));
const groups = racks.map((g, t) =>
  g.map((name, i) => ({
    slot: 10 * t + i,
    name: name.split("|")[0],
    items: schema.filter((o) => o.t === t && o.i === i),
  })),
);
const modes = [
    "Vocal EQ · 15 Bands",
    "Graphic EQ · 31 Bands",
    "Parametric EQ · 1–16",
  ],
  visuals = [
    "Waveform",
    "Spectrum Analyzer",
    "VU Meter",
    "LUFS Meter",
    "Oscilloscope",
  ];
function make(index) {
  let v = [
    [-0, 0, 0, 0, 0, 0],
    [0, 2, 70, 6, 4, 5],
    [1, 1, 80, 5, 2, 3],
    [0, 1, 65, 5, 5, 6],
    [1, 2, 90, 7, 2, 4],
    [0, 1, 75, 3, 2, 4],
    [0, 1, 65, 2, 4, 7],
    [3, 1, 60, 2, 0, 3],
    [0, 1, 80, 3, 2, 4],
    [0, 0, 90, 5, 3, 4],
    [0, 0, 100, 6, 4, 4],
    [1, 1, 85, 5, 3, 4],
    [0, 2, 90, 5, 3, 5],
    [1, 1, 90, 6, 2, 4],
    [0, 1, 75, 2, 3, 6],
    [1, 1, 80, 4, 2, 3],
    [0, 2, 80, 5, 5, 6],
    [0, 1, 70, 4, 3, 5],
    [0, 0, 100, 6, 1, 1],
    [0, 1, 90, 5, 3, 4],
    [0, 1, 110, 4, 1, 1],
    [0, 2, 95, 6, 2, 2],
    [0, 1, 75, 4, 4, 5],
    [0, 0, 85, 5, 2, 2],
  ][index] || [0, 0, 0, 0, 0, 0];
  let curve = [-4, 1, 2, 1, 0, -2, -3, -1, 0, 2, 3, 2, -1, 2, 1].map((a, i) =>
    index === 0
      ? 0
      : Math.round(a * (i < 5 ? v[4] / 4 : i > 8 ? v[3] / 6 : 0.75) * 2) / 2,
  );
  let a = {
    b: v,
    eq: 0,
    filters: Array(8).fill(0),
    bands: [
      curve,
      freq[1].map(
        (f) =>
          curve[
            freq[0].reduce(
              (m, x, i) => (Math.abs(x - f) < Math.abs(freq[0][m] - f) ? i : m),
              0,
            )
          ],
      ),
      [63, 140, 300, 700, 1600, 3100, 7200, 15000].map((f, i) => [
        f,
        curve[i * 2],
        1.2,
      ]),
    ],
    on: {},
    types: {},
    params: schema.map((o) => o.params.map((v) => v.def)),
    voice: 1,
    wet: 22,
  };
  a.lowBand = dup(a.params[3]);
  a.highBand = dup(a.params[3]);
  for (let g of groups.flat()) {
    a.types[g.slot] = g.items[0].id;
    a.on[g.slot] = false;
  }
  if (!index) return a;
  let on = [10, 11, 13, 21];
  if (index === 7 || index === 5 || index === 15) a.types[10] = 2;
  if ([16, 19, 21].includes(index)) a.types[11] = 3;
  if ([18, 19, 20, 23].includes(index)) {
    on.push(20);
    a.types[20] = 7;
  }
  if ([3, 6, 14, 16, 17, 22].includes(index)) on.push(30);
  if (index >= 8 && index <= 15) {
    on.push(40, 43);
    a.types[40] = [19, 21, 22, 20, 21, 20, 19, 19][index - 8];
    if ([8, 9, 10, 11, 13].includes(index)) on.push(41);
    a.types[41] = index === 8 ? 24 : 23;
    a.wet = [45, 75, 85, 66, 52, 55, 38, 34][index - 8];
  }
  on.forEach((k) => (a.on[k] = true));
  a.params[0][0] = index === 7 ? -28 : index >= 16 ? -21 : -18;
  return a;
}
function validate(input) {
  let a = make(0),
    num = (n, d, r) => (Number.isFinite(n) ? limit(n, r[0], r[1]) : d);
  if (!input || !Array.isArray(input.b) || !Array.isArray(input.params))
    throw Error("Invalid preset");
  a.b = a.b.map((d, i) => num(input.b[i], d, br(i)));
  for (let g of groups.flat()) {
    a.on[g.slot] = !!input.on?.[g.slot];
    if (g.items.some((e) => e.id === input.types?.[g.slot]))
      a.types[g.slot] = input.types[g.slot];
  }
  a.params = a.params.map((p, i) =>
    p.map((d, j) => num(input.params[i]?.[j], d, schema[i].params[j].r)),
  );
  for (let n of ["lowBand", "highBand"])
    a[n] = a[n].map((d, j) => num(input[n]?.[j], d, schema[3].params[j].r));
  if (Array.isArray(input.bands?.[2]) && input.bands[2].length)
    a.bands[2] = input.bands[2].slice(0, 16).map(() => [1000, 0, 1.2]);
  a.bands = a.bands.map((arr, i) =>
    arr.map((v, j) =>
      i === 2
        ? v.map((k, l) =>
            num(
              input.bands?.[i]?.[j]?.[l],
              k,
              [ranges.Frequency, [-12, 12], ranges.Q][l],
            ),
          )
        : num(input.bands?.[i]?.[j], 0, [-12, 12]),
    ),
  );
  a.filters = a.bands[2].map((_, j) =>
    [1, 2, 4, 5, 6].includes(input.filters?.[j]) ? input.filters[j] : 0,
  );
  a.voice = Math.round(num(input.voice, 1, [0, 12]));
  a.eq = Math.round(num(input.eq, 0, [0, 2]));
  a.wet = num(input.wet, 22, percent);
  return a;
}
let f = make(1),
  saved = dup(f),
  opts = dup(opts0),
  preset = names[1],
  custom = [],
  alt = make(0),
  side = 0,
  historyA = [],
  historyB = [],
  undo = [],
  redo = [],
  enabled = true,
  mute = false,
  listen = false,
  device = { input: {}, output: {} },
  channels = 2,
  tab = 0,
  active = [0, 1, 1, 0, 0, 0],
  settings = -1,
  selectedBand = 0,
  mb = 1,
  cat = 0,
  record = 0,
  recPath = "",
  cal = null,
  level = {},
  startDir = "",
  ready = false;
const dirty = () => JSON.stringify(f) !== JSON.stringify(saved),
  isUser = () => custom.some((c) => c.name === preset);
const resolved = (dev, id) =>
  id ? (dev?.list?.some((x) => x[0] === id) ? id : "") : dev?.def || "";
function signal(fOverride) {
  return patchFor(fOverride || f);
}
function patchFor(f) {
  let a = {};
  for (let g of groups.flat()) {
    let id = f.types[g.slot];
    if (isBypassed(Math.floor(g.slot / 10)) || !f.on[g.slot]) continue;
    let v = f.params[id].slice(),
      k = keys[id];
    if (id === 3) {
      a.lowBand = dup(f.lowBand);
      a.highBand = dup(f.highBand);
    }
    if (k === "room") {
      v =
        id === 19
          ? [...v, 0, 0]
          : id === 20
            ? [40, v[0], v[1], 100 - v[2], v[3], 0, 1]
            : id === 21
              ? [v[0], v[1], 20, 45, v[3], v[2], 2]
              : [v[0], v[1], v[2], 60, v[3], 0, 3];
    }
    if (k === "delay")
      v =
        id === 23
          ? [...v, 0]
          : id === 24
            ? [v[0], v[0], v[1], 0, v[2], 1]
            : [v[0], v[0], v[1], v[2], v[3], 2];
    if (k === "mod")
      v = id === 26 ? [...v, 14] : [0.75, v[0] * 2, 0, v[3], v[1], v[2], 1];
    if (id === 29) v.push(f.voice);
    a[k] = v;
  }
  return {
    active: a,
    filters: f.eq === 2 ? f.filters : [],
    bands: isBypassed(0)
      ? []
      : f.eq === 2
        ? f.bands[2]
        : freq[f.eq].map((h, i) => [h, f.bands[f.eq][i], f.eq ? 4.3 : 2.1]),
    wet: f.wet,
    b: f.b,
  };
}
function outputChoices() {
  const choices = [];
  for (const key of ["vb", "micfx"]) {
    const sink = device.output?.[key], source = device.input?.[key];
    if (sink?.length === 1 && source?.length === 1)
      choices.push({key, id:sink[0][0], label:key === "vb" ? "CABLE Input" : "MicFX Virtual Audio", name:source[0][1]});
  }
  for (const [id,label] of device.output?.virtual || [])
    choices.push({key:id,id,label,name:""});
  return choices;
}
function virtualRoute() {
  const choices = outputChoices();
  const route = choices.find(c=>c.key === opts.outputDevice);
  const on = ["on","vb","micfx"].includes(opts.output);
  return {choices, on, paired:!!route, output:on && route ? route.id : "",
          label:route?.label || (opts.outputDevice==="vb" ? "CABLE Input · Offline" : "Disconnected"),
          name:route?.name || ""};
}
function config() {
  if (!ready) return;
  const input = resolved(device.input, opts.input);
  const output = input ? virtualRoute().output : "";
  const monitor = resolved(device.output, opts.monitor);
  send("config", {
    patch: signal(),
    transition: cats.map((_, i) => +isBypassed(i)).join("") + f.eq,
    input,
    output,
    monitor,
    fx: enabled,
    mute,
    listen,
    channel: opts.channel,
    volume: opts.volume / 100,
    buffer: [0, 256, 768, 2048, opts.buffer][opts.mode] ?? 0,
  });
}
let pending;
function save() {
  if (!ready) return;
  clearTimeout(pending);
  send("persist", {
    opts,
    tab,
    custom,
    preset,
    enabled,
    mute,
    live: f,
    baseline: saved,
  });
}
function sync() {
  config();
  clearTimeout(pending);
  pending = setTimeout(save, 250);
}
function stack() {
  undo.push(dup(f));
  redo = [];
  if (undo.length > 64) undo.shift();
}
function transact(fn) {
  stack();
  fn();
  sync();
  draw();
}
function stateFlip() {
  [alt, f] = [f, alt];
  side = 1 - side;
  undo = [];
  redo = [];
  sync();
  draw();
}
function applyPreset(n, a) {
  f = dup(a);
  saved = dup(a);
  preset = n;
  undo = [];
  redo = [];
  side = 0;
  alt = make(0);
  sync();
  dismiss();
  draw();
}
function setMute() {
  mute = !mute;
  config();
  save();
  if (opts.alerts) send("notify", mute);
  toast(mute ? "Microphone muted" : "Microphone unmuted");
  draw();
}
function setWindow(retry = false) {
  send("window", { ...opts, retry });
}
function init(d) {
  startDir = d.dir || "";
  try {
    let o = d.state;
    if (o) {
      for (const [k, v] of Object.entries(opts0)) {
        if (typeof o.opts?.[k] === typeof v) opts[k] = o.opts[k];
      }
      if (!o.opts?.outputDevice && opts.output === "micfx") opts.outputDevice = "micfx";
      custom = (o.custom || []).map((a) => ({
        name: String(a.name).slice(0, 30),
        state: validate(a.state),
      }));
      if (!/^[01]{6}$/.test(opts.bypass)) opts.bypass = "000000";
      if (Number.isInteger(o.tab) && cats[o.tab]) tab = o.tab;
      if (opts.remember && o.live) {
        f = validate(o.live);
        saved = o.baseline?.b ? validate(o.baseline) : make(0);
        preset = String(o.preset);
      }
      if (opts.power) enabled = o.enabled !== false;
      if (opts.silence) mute = !!o.mute;
      listen = opts.monitorBoot;
    }
  } catch (e) {
    toast("Could not restore all preferences.");
  }
  if (!opts.dir) opts.dir = startDir;
  if (!opts.key || opts.hot === "Unavailable" || !opts.hot) {
    opts.key = 77;
    opts.mods = 6;
    opts.hot = "Ctrl + Shift + M";
  }
  ready = true;
  setWindow();
  draw();
  config();
}
