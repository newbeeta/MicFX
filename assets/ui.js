// All positions use a common logical 1250 x 790 surface.
let hits = [],
  scale = 1,
  drag,
  hover,
  notice,
  hook,
  closeFn,
  activeTip,
  lastPt,
  softMute = false,
  clipAt = 0;
const controls = $("ui"),
  menu = $("drop"),
  shade = $("shade"),
  tr = (en, id) => (opts.lang ? id : en),
  hideTip = () => {
    clearTimeout(hover);
    $("tip").hidden = true;
  };
function resize() {
  scale = Math.min(innerWidth / 1250, innerHeight / 790);
  let st = $("app").style;
  st.transform = "scale(" + scale + ")";
  st.left = (innerWidth - 1250 * scale) / 2 + "px";
  st.top = (innerHeight - 790 * scale) / 2 + "px";
}
window.onresize = resize;
resize();
const pos = (e) => {
  let r = controls.getBoundingClientRect();
  return [(e.clientX - r.left) / scale, (e.clientY - r.top) / scale];
};
function toast(t, ms = 2400) {
  clearTimeout(notice);
  $("toast").textContent = t;
  $("toast").hidden = false;
  notice = setTimeout(() => ($("toast").hidden = true), ms);
}
function dismiss() {
  hideTip();
  menu.hidden = shade.hidden = true;
  hook = null;
  closeFn = null;
  if (cal || review) send("sample", "clear");
  review = false;
  cal = null;
  $("progress").hidden = true;
}
const esc = (v) =>
  String(v)
    .replaceAll("&", "&amp;")
    .replaceAll('"', "&quot;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
const tips = {
  Input: [
    "Adjust microphone gain before effects",
    "Atur level mikrofon sebelum efek",
  ],
  Output: [
    "Change the final level before limiting",
    "Atur level akhir sebelum limiter",
  ],
  "Low Cut": [
    "Remove rumble below this frequency",
    "Kurangi gemuruh di bawah frekuensi ini",
  ],
  Clarity: ["Bring consonants forward", "Perjelas artikulasi"],
  "Bass Boost": ["Add low-end weight", "Tambahkan bobot frekuensi rendah"],
  Warmth: ["Add gentle harmonic saturation", "Tambahkan harmonik halus"],
  Threshold: ["Set the trigger level", "Tentukan ambang kerja efek"],
  Ratio: [
    "Set compression or expansion strength",
    "Atur kekuatan kompresi atau ekspansi",
  ],
  Attack: [
    "Time to respond to incoming sound",
    "Waktu untuk merespons suara masuk",
  ],
  Hold: [
    "Keep the gate open between syllables",
    "Pertahankan gate di antara suku kata",
  ],
  Release: [
    "Time to recover after the signal falls",
    "Waktu pemulihan setelah sinyal turun",
  ],
  Knee: [
    "Smooth the transition into compression",
    "Perhalus transisi kompresi",
  ],
  Mix: ["Blend dry and processed sound", "Campur suara asli dengan hasil efek"],
  Makeup: [
    "Restore volume after compression",
    "Kembalikan volume setelah kompresi",
  ],
  Frequency: ["Choose the target frequency", "Pilih frekuensi sasaran"],
  Q: ["Higher values narrow the band", "Nilai tinggi mempersempit rentang"],
  Gain: ["Boost or reduce level", "Naikkan atau turunkan level"],
  Decay: ["Set the length of the reverb tail", "Tentukan durasi gema"],
  Delay: ["Set echo spacing", "Atur jeda pantulan"],
  Reduction: ["Set the maximum attenuation", "Atur batas peredaman"],
  Ceiling: ["Limit output peaks", "Batasi puncak suara"],
  Lookahead: [
    "Delay audio to anticipate peaks",
    "Tunda audio untuk mengantisipasi puncak",
  ],
  Preserve: [
    "Protect speech from noise removal",
    "Jaga artikulasi saat meredam noise",
  ],
  Damping: [
    "Soften high frequencies in the echo",
    "Lembutkan frekuensi tinggi pantulan",
  ],
  Feedback: [
    "Control how often echoes repeat",
    "Atur banyaknya pengulangan gema",
  ],
  Width: ["Adjust stereo separation", "Atur lebar stereo"],
  Pitch: ["Shift pitch in semitones", "Geser nada dalam semiton"],
  Formant: ["Shift vocal resonance", "Geser resonansi vokal"],
  "Voice Mix": [
    "Blend the voice character",
    "Campur karakter dengan suara asli",
  ],
  "Room Size": ["Set simulated room size", "Atur ukuran ruang simulasi"],
  "Master Wet/Dry": [
    "Set the level of all Space returns",
    "Atur intensitas seluruh efek Space",
  ],
};
const help = (k) =>
  tips[k] ? tr(...tips[k]) : tr("Adjust " + k, "Sesuaikan " + k);
function hit(x, y, w, h, t, fn, extra = {}) {
  let i = hits.push({ t, fn, layoutX, offsetX, offsetY, ...extra }) - 1;
  s += `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="5" data-h="${i}" role="button" tabindex="0" aria-label="${esc(t)}" style="cursor:${extra.cursor || "pointer"}"/>`;
}
const clip = (a, n = 30) =>
  String(a).length > n ? String(a).slice(0, n - 1) + "…" : String(a);
function popup(x, y, w, h = 460) {
  hideTip();
  menu.innerHTML = "";
  menu.hidden = false;
  menu.style.cssText = `left:${limit(x, 6, 1244 - w)}px;top:${limit(y, 6, 782 - h)}px;width:${w}px;max-height:${h}px`;
}
function smallIcon(n) {
  let old = s;
  s = "";
  icon(n, 12, 12, 21);
  let out = '<svg viewBox="0 0 24 24">' + s + "</svg>";
  s = old;
  return out;
}
function act(t, fn, cls = "", parent = menu, n = "", hint = "") {
  let b = document.createElement("button");
  b.className = cls;
  b.textContent = t;
  b.setAttribute("aria-label", hint || t || n);
  if (!t) b.setAttribute("aria-label", hint || n);
  if (n) b.insertAdjacentHTML("afterbegin", smallIcon(n));
  b.onclick = () => {
    if (parent === menu) menu.hidden = true;
    fn();
  };
  parent.append(b);
  return b;
}
function list(x, y, w, a, selected, fn) {
  popup(x, y, w, Math.min(470, a.length * 42 + 20));
  a.forEach((t, i) =>
    act(
      (i === selected ? "✓  " : "　 ") + t,
      () => {
        fn(i);
        draw();
      },
      i === selected ? "hot" : "",
    ),
  );
}
function dialog(title, desc, actions, initial, close) {
  dismiss();
  shade.hidden = false;
  $("title").textContent = title;
  $("desc").textContent = desc;
  $("actions").innerHTML = "";
  let e = $("edit");
  e.hidden = initial === undefined;
  e.value = initial ?? "";
  if (!e.hidden) {
    e.focus();
    e.select();
  }
  closeFn = close;
  actions.forEach(([k, fn], i) =>
    act(
      k,
      () => {
        let v = e.value.trim();
        dismiss();
        fn(v);
      },
      i === actions.length - 1 ? "primary" : "",
      $("actions"),
    ),
  );
}
function cancel() {
  let c = closeFn;
  dismiss();
  c?.();
  draw();
}
$("x").onclick = cancel;
shade.onpointerdown = (e) => {
  if (e.target === shade) cancel();
};
function ask(name, v, fn) {
  dialog(
    name,
    tr("Enter a value.", "Masukkan nilai."),
    [
      [
        "Apply",
        (v) => {
          if (v !== "" && isFinite(+v)) fn(+v);
        },
      ],
    ],
    String(v),
  );
}
const value = (v, r) => String(+v.toFixed(2)) + (r[3] || ""),
  frac = (v, r) => (v - r[0]) / (r[1] - r[0]);
function adjust(x, y, w, h, name, arr, i, r, def, axis = "knob", isFx = true) {
  let set = (v) => {
    arr[i] = +limit(Math.round(v / r[2]) * r[2], r[0], r[1]).toFixed(3);
    sync();
    draw();
  };
  let change = (v) => {
    if (isFx) stack();
    set(v);
  };
  let activate = () => ask(name, arr[i], change);
  hit(x, y, w, h, help(name) + " · " + value(arr[i], r), activate, {
    cursor: axis === "x" ? "ew-resize" : "ns-resize",
    reset: () => change(def),
    scroll: (d) => change(arr[i] + d * r[2]),
    down: (a, b, e) => {
      if (isFx) stack();
      let old = arr[i];
      let move = (m, n, ev) => {
        let ratio =
          axis === "knob" || ev.shiftKey
            ? frac(old, r) + (m - a + b - n) / (ev.shiftKey ? 1300 : 180)
            : axis === "x"
              ? (m - x) / w
              : 1 - (n - y) / h;
        set(r[0] + ratio * (r[1] - r[0]));
      };
      if (axis !== "knob" && !e.shiftKey) move(a, b, e);
      return move;
    },
  });
  return activate;
}
function onParam(n, arr, i, r, d, cx, cy, radius, alive = true) {
  let x = arr[i],
    val = value(x, r);
  if (!alive) s += '<g opacity=".39">';
  knob(cx, cy, n + "~" + val + "~" + frac(x, r), radius);
  if (!alive) {
    s += "</g>";
    return;
  }
  let edit = adjust(
    cx - 45,
    cy - radius - 32,
    90,
    radius * 2 + 35,
    n,
    arr,
    i,
    r,
    d,
  );
  hit(cx - 45, cy + radius + 3, 90, 24, help(n), edit);
}
document.addEventListener(
  "keydown",
  (e) => {
    if (e.key === "Tab") document.documentElement.classList.add("keyboard");
  },
  true,
);
document.addEventListener(
  "pointerdown",
  () => document.documentElement.classList.remove("keyboard"),
  true,
);
let pressed;
controls.addEventListener("pointerdown", (e) => {
  if (!menu.hidden) {
    dismiss();
    return;
  }
  let t = hits[e.target.dataset.h];
  if (!t || e.button !== 0) return;
  hideTip();
  let [x, y] = pos(e);
  pressed = [t, x, y];
  if (t.drag) {
    send("drag");
    return;
  }
  if (t.down) {
    e.preventDefault();
    controls.setPointerCapture(e.pointerId);
    let xx = (v) => (v - t.offsetX) / t.layoutX,
      yy = (v) => v - t.offsetY;
    let move = t.down(xx(x), yy(y), e);
    drag = move ? (a, b, ev) => move(xx(a), yy(b), ev) : null;
  }
});
controls.onpointermove = (e) => {
  let [x, y] = pos(e);
  lastPt = [x, y];
  if (drag) {
    drag(x, y, e);
    return;
  }
  let t = hits[e.target.dataset.h];
  if (t === activeTip) return;
  hideTip();
  activeTip = t;
  if (t && t.t && !t.drag)
    hover = setTimeout(() => {
      if (!menu.hidden || !shade.hidden) return;
      let k = $("tip");
      k.textContent = t.t;
      k.hidden = false;
    }, 490);
};
controls.onpointerleave = () => {
  hideTip();
  activeTip = null;
};
controls.onpointerup = (e) => {
  if (!pressed) return;
  let [t, a, b] = pressed,
    [x, y] = pos(e);
  pressed = null;
  drag = null;
  if (!t.down && !t.drag && Math.hypot(x - a, y - b) < 10) t.fn();
};
controls.onlostpointercapture = () => (drag = null);
controls.ondblclick = (e) => hits[e.target.dataset.h]?.reset?.(e);
controls.oncontextmenu = (e) => {
  e.preventDefault();
  hits[e.target.dataset.h]?.remove?.();
};

controls.onwheel = (e) => {
  let k = hits[e.target.dataset.h];
  if (k?.scroll) {
    e.preventDefault();
    k.scroll(-Math.sign(e.deltaY));
  }
};
let held = null,
  layoutX = 1,
  offsetX = 0,
  offsetY = 0;
const isBypassed = (i) => opts.bypass[i] === "1" || held === i;
function clearHold(refresh = true) {
  if (held === null) return;
  held = null;
  config();
  if (refresh) draw();
}
function switchTab(i) {
  clearHold(false);
  settings = -1;
  tab = i;
  save();
  draw();
}
function toggleTab() {
  if (off || held !== null) return;
  let bits = opts.bypass.split("");
  bits[tab] = isBypassed(tab) ? "0" : "1";
  opts.bypass = bits.join("");
  config();
  save();
  draw();
}
function switchPower() {
  held = null;
  enabled = !enabled;
  sync();
  draw();
  toast(enabled ? "Effects enabled" : "Original microphone");
}
window.addEventListener("keyup", (e) => {
  if (e.code === opts.holdCode) clearHold();
});
window.addEventListener("blur", () => clearHold());
document.addEventListener("visibilitychange", () => {
  if (document.hidden) clearHold();
});
function nav() {
  const slim = opts.compact && settings < 0,
    width = slim ? 74 : 240,
    start = width + 39;
  rect(0, 0, width, 724, "#090b1266");
  L(width, 0, width, 724, "#ffffff12");
  icon("Menu", 36, 35, 23, mut);
  hit(10, 9, 52, 50, tr("Toggle sidebar", "Ringkas atau buka sidebar"), () => {
    opts.compact = !opts.compact;
    save();
    draw();
  });
  if (!slim) logo(88, 34, 0.84);
  hit(225, 0, 802, 35, tr("Drag to move", "Geser jendela"), () => {}, {
    drag: true,
    cursor: "move",
  });
  icon(mute ? "MicOff" : "Mic", 1057, 33, 24, mute ? red : white);
  hit(1034, 7, 44, 48, "Mute · " + opts.hot, setMute);
  icon("Power", 1102, 33, 30, hi, 2.5);
  hit(
    1080,
    7,
    44,
    48,
    tr("Toggle all effects", "Aktifkan atau matikan semua efek"),
    switchPower,
  );
  L(1143, 21, 1143, 45, line);
  icon("Minus", 1175, 33);
  icon("X", 1220, 33);
  ["min", "close"].forEach((k, i) =>
    hit(1154 + i * 45, 10, 42, 46, i ? "Close" : "Minimize", () => {
      clearHold();
      save();
      send(k);
    }),
  );
  text(start, 49, "PRESET", 12, mut, "start", 600);
  let title = clip(preset, 28) + (dirty() ? " ★" : "");
  text(start, 98, title, 36, off ? dim : white, "start", 600);
  let measure = $("vis").getContext("2d");
  measure.font = "600 36px Poppins";
  let len = Math.min(755, measure.measureText(title).width + 27);
  icon("ChevronDown", start + len, 85, 25);
  if (!off)
    hit(
      start,
      57,
      len + 25,
      55,
      tr("Choose or save preset", "Pilih atau simpan preset"),
      presetMenu,
    );
  Object.assign($("vis").style, {
    left: start + "px",
    width: 1210 - start + "px",
  });
  hit(
    start,
    123,
    1210 - start,
    136,
    tr("Switch visualizer", "Ganti visualisasi"),
    () => chooseVisual(start, 160),
  );
  L(start, 274, 1210, 274, "#ffffff20");
  if (settings < 0) {
    cats.forEach((name, i) => {
      let y = 94 + 41 * i;
      if (tab === i) rect(13, y - 19, width - 26, 38, "#ffffff16", 10);
      icon(
        [
          "SlidersHorizontal",
          "Gauge",
          "RotateCcw",
          "Star",
          "CircleDot",
          "AudioLines",
        ][i],
        37,
        y,
        20,
        off || isBypassed(i) ? dim : i === tab ? sky : mut,
      );
      if (!slim)
        text(
          65,
          y + 5,
          name,
          15,
          off || isBypassed(i) ? dim : i === tab ? white : mut,
          "start",
          i === tab ? 600 : 400,
        );
      if (!off)
        hit(
          12,
          y - 19,
          width - 24,
          38,
          name + (isBypassed(i) ? " · Bypass" : ""),
          () => switchTab(i),
        );
    });
    L(20, 334, width - 20, 334, line);
    if (slim) {
      icon("SlidersHorizontal", 36, 375);
      hit(13, 353, 48, 45, "Basic", () => set("compact", false));
    } else {
      text(25, 366, "BASIC", 12, mut, "start", 600);
      basic.forEach((k, i) => {
        let y = 394 + 39 * i,
          v = f.b[i],
          r = br(i),
          c = off ? dim : white;
        text(25, y, k, 13, c);
        end(
          215,
          y,
          (i < 2 && v > 0 ? "+" : "") + (i === 2 && !v ? "Off" : value(v, r)),
          13,
          mut,
        );
        L(26, y + 13, 214, y + 13, line, 3);
        let x = 26 + 188 * frac(v, r);
        L(26, y + 13, x, y + 13, hi, 3);
        circle(x, y + 13, 6, c);
        if (!off) {
          let edit = adjust(26, y + 3, 188, 22, k, f.b, i, r, 0, "x");
          hit(25, y - 15, 192, 18, help(k), edit);
        }
      });
    }
    L(20, 623, width - 20, 623, line);
    icon("Star", 36, 650, 20, hi);
    icon("Settings", 36, 694);
    if (!slim) {
      text(63, 655, "Smart Calibration", 15, hi);
      text(63, 699, "Settings", 15);
    }
    if (!off)
      hit(11, 630, width - 22, 40, "Smart Calibration", () => {
        clearHold();
        calibrate();
      });
    hit(11, 673, width - 22, 41, "Settings", () => {
      clearHold(false);
      settings = 0;
      draw();
    });
  } else {
    icon("ArrowLeft", 35, 103, 21, sky);
    text(61, 109, "Back to Effects", 16, sky);
    hit(12, 80, 220, 48, "Back to Effects · Esc", back);
    settingsNames.forEach((k, j) => {
      let y = 185 + j * 49;
      if (settings === j) rect(12, y - 20, 215, 40, "#ffffff15", 9);
      icon(
        ["Headphones", "Gauge", "CircleDot", "Keyboard", "SlidersHorizontal"][
          j
        ],
        36,
        y,
        20,
        settings === j ? sky : mut,
      );
      text(60, y + 6, k, 15);
      hit(12, y - 21, 215, 42, k, () => {
        settings = j;
        draw();
      });
    });
    icon("LogOut", 36, 688, 20, red);
    text(61, 693, "Exit MicFX", 16, red);
    hit(15, 664, 206, 46, "Exit MicFX", exitApp);
  }
  rect(0, 724, 1250, 66, "#08090c");
  L(0, 724, 1250, 724, line);
  let mic =
    device.input?.list?.find(
      (a) => a[0] === resolved(device.input, opts.input),
    )?.[1] || "Select microphone";
  rect(16, 737, 292, 41, "#ffffff0e", 12);
  icon("Mic", 38, 757, 19, sky);
  text(58, 762, clip(mic, 27), 14);
  icon("ChevronDown", 286, 757, 18);
  hit(16, 735, 292, 44, mic, () => devices("input", 16, 726));
  circle(556, 757, 21, white);
  if (record) rect(548, 749, 16, 16, red, 3);
  else circle(556, 757, 10, red);
  s += '<g id="timer">';
  mid(638, 764, duration(), 18, record ? red : white);
  s += "</g>";
  icon("Headphones", 719, 757, 25, listen ? blue : white);
  hit(530, 732, 52, 52, tr("Record WAV · FX on records processed audio, FX off records the original. Mute records silence.", "Rekam WAV · FX aktif merekam hasil efek, FX mati merekam suara asli. Mute merekam hening."), () =>
    record ? send("stop") : send("record", { bits: opts.bits, dir: opts.dir }),
  );
  hit(693, 732, 52, 52, "Monitor", () => {
    if (!listen && !resolved(device.output, opts.monitor))
      return toast("Monitor unavailable");
    listen = !listen;
    sync();
    draw();
  });
}
function draw() {
  hideTip();
  activeTip = null;
  s = defs;
  hits = [];
  off = !enabled;
  hi = off ? dim : blue;
  $("vis").hidden = !!wizard;
  if (wizard) {
    drawSetup();
    return;
  }
  nav();
  if (settings >= 0) {
    text(280, 335, settingsNames[settings], 26, white, "start", 600);
    offsetY = 98;
    s += '<g transform="translate(-28 98)">';
    offsetX = -28;
    drawSettings();
    s += "</g>";
  } else {
    const slim = opts.compact,
      x = slim ? 113 : 279,
      skip = isBypassed(tab);
    text(x, 330, cats[tab], 26, off || skip ? dim : white, "start", 600);
    if (skip)
      text(x + 215, 328, held === tab ? "HOLD · BYPASS" : "BYPASS", 13, mut);
    if (!off)
      hit(
        x,
        292,
        208,
        53,
        tr("Click to bypass · Hold ", "Klik untuk bypass · Tahan ") +
          opts.holdLabel +
          tr(" to compare", " untuk membandingkan"),
        toggleTab,
      );
    offsetY = 99;
    layoutX = 1;
    offsetX = slim ? -172 : -6;
    s +=
      '<g transform="translate(' +
      offsetX +
      " 99) scale(" +
      layoutX +
      ' 1)" ' +
      (skip || off
        ? 'style="opacity:.46;filter:grayscale(1);pointer-events:none" inert=""'
        : "") +
      ">";
    let first = hits.length;
    if (tab) drawRack();
    else drawEQ();
    if (skip || off) hits.splice(first);
    s += "</g>";
  }
  layoutX = 1;
  offsetY = offsetX = 0;
  if (settings < 0 && !off && !isBypassed(tab)) {
    ["Undo2", "Redo2", "RotateCcw"].forEach((k, i) => {
      icon(
        k,
        1118 + i * 48,
        757,
        20,
        i < 2 && !(i === 0 ? undo : redo).length ? dim : white,
      );
      hit(
        1098 + i * 48,
        739,
        40,
        37,
        tr(
          ["Undo", "Redo", "Reset current tab"][i],
          ["Urungkan", "Ulangi", "Atur ulang tab"][i],
        ),
        () => {
          if (i === 2)
            return transact(() => {
              let reset = make(0);
              if (!tab) {
                if (f.eq === 2) f.filters = reset.filters;
                f.bands[f.eq] = reset.bands[f.eq];
                return;
              }
              for (let g of groups[tab]) {
                f.on[g.slot] = false;
                f.types[g.slot] = reset.types[g.slot];
                for (let o of g.items) f.params[o.id] = reset.params[o.id];
              }
              if (tab === 1) {
                f.lowBand = reset.lowBand;
                f.highBand = reset.highBand;
              }
              if (tab === 4) f.wet = reset.wet;
              if (tab === 5) f.voice = reset.voice;
            });
          let [from, to] = i ? [redo, undo] : [undo, redo];
          if (from.length) {
            to.push(f);
            f = from.pop();
            sync();
            draw();
          }
        },
      );
    });
  }
  controls.innerHTML = s;
  visual(level);
  if (settings < 0 && (off || isBypassed(tab)))
    controls.lastElementChild.querySelectorAll("[data-h]").forEach((el) => {
      el.removeAttribute("data-h");
      el.setAttribute("fill", "transparent");
      el.removeAttribute("tabindex");
    });
}
// Magnitude in dB of the digital filters in dsp.rs, on a log frequency axis.
function responseDb(h, z, g, q, k) {
  const x = Math.tan((Math.PI * h) / 48000) / Math.tan((Math.PI * z) / 48000),
    t = x * x,
    A = 10 ** (g / 40),
    loss = (1 - t) ** 2,
    v = t / q ** 2;
  let ratio;
  if (k === 1 || k === 2 || k === 4)
    ratio = (k === 1 ? t * t : k === 2 ? 1 : loss) / (loss + v);
  else if (k === 5 || k === 6) {
    let m = k === 5 ? t : 1 / t,
      v = (A * m) / Math.min(q, 1.5) ** 2;
    ratio = (A * A * ((A - m) ** 2 + v)) / ((1 - A * m) ** 2 + v);
  } else ratio = (loss + v * A * A) / (loss + v / (A * A));
  return 10 * Math.log10(Math.max(1e-10, ratio));
}
function drawEQ() {
  const extra = opts.compact ? 166 : 0,
    modeStart = 880 + extra;
  ["Vocal EQ", "Graphic", "Parametric"].forEach((label, j) => {
    const x = modeStart + 108 * j,
      ww = j === 2 ? 122 : 101;
    rect(x, 202, ww, 35, j === f.eq ? white : "#ffffff10", 10);
    mid(x + ww / 2, 225, label, 14, j === f.eq ? blk : white, 600);
    hit(x, 202, ww, 35, label, () => {
      if (f.eq !== j) transact(() => (f.eq = j));
    });
  });
  if (f.eq === 2) {
    selectedBand = limit(selectedBand, 0, f.bands[2].length - 1);
    const kinds = [0, 5, 6, 1, 2, 4],
      labels = [
        "Bell",
        "Low Shelf",
        "High Shelf",
        "High Pass",
        "Low Pass",
        "Notch",
      ],
      k = f.filters[selectedBand] || 0;
    field(536, 267, 161, 31, labels[kinds.indexOf(k)]);
    hit(536, 267, 161, 31, "Filter type", () =>
      list(530, 397, 170, labels, kinds.indexOf(k), (j) =>
        transact(() => {
          f.filters[selectedBand] = kinds[j];
          if (kinds[j] >= 5) f.bands[2][selectedBand][2] = 0.707;
        }),
      ),
    );
    text(717, 288, f.bands[2].length + "/16", 14, mut);
    text(801, 288, "Spectrum", 14);
    toggle(931, 282, opts.spectrum);
    hit(798, 265, 164, 37, "Spectrum", () => set("spectrum", !opts.spectrum));
    if (opts.spectrum)
      s +=
        '<path id="eqSpectrum" fill="#85aeff30" stroke="#b4caff45" pointer-events="none"/>';
  }

  function compare() {
    stateFlip();
  }

  ["A", "B"].forEach((n, i) => {
    mid(1160 + extra + 40 * i, 288, n, 15, i === side ? hi : white);
    hit(
      1140 + extra + 40 * i,
      267,
      40,
      31,
      tr("Compare A and B", "Bandingkan A dan B"),
      () => {
        if (i !== side) compare();
      },
    );
  });
  let x0 = 333,
    y0 = 319,
    w = 885 + extra,
    h = f.eq === 2 ? 145 : 182,
    b = f.bands[f.eq];
  [12, 6, 0, -6, -12].forEach((v, i) => {
    let y = y0 + (h * i) / 4;
    end(319, y + 5, v > 0 ? "+" + v : v, 13);
    L(x0, y, x0 + w, y, i === 2 ? "#565a63" : "#292c32");
  });
  text(288, 312, "dB", 11, mut);
  if (f.eq === 2) {
    selectedBand = limit(selectedBand, 0, b.length - 1);
    let X = (z) => x0 + (Math.log10(z / 20) * w) / 3,
      Y = (v) => y0 + h / 2 - (h * v) / 24;
    [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000].forEach((v) => {
      let x = X(v);
      L(x, y0, x, 464, line);
      mid(x, 483, v > 999 ? v / 1000 + "k" : v, 12, mut);
    });
    // Include every band centre as an exact vertex on the summed response.
    const total = (hz) =>
      b.reduce(
        (sum, [z, g, q], j) => sum + responseDb(hz, z, g, q, f.filters[j]),
        0,
      );
    const yAt = (hz) => Y(limit(total(hz), -12, 12));
    const points = Array.from({ length: 513 }, (_, i) => 20 * 1000 ** (i / 512))
      .concat(b.map((a) => a[0]))
      .sort((a, b) => a - b);
    path(
      points.map((hz, j) => (j ? "L" : "M") + X(hz) + " " + yAt(hz)).join(""),
      hi,
      2,
    );
    hit(x0, y0, w, h, "Double-click to add a band", () => {}, {
      reset: (e) => {
        if (b.length >= 16) return toast("16 bands maximum");
        let [x, y] = pos(e);
        x += opts.compact ? 172 : 6;
        y -= 99;
        transact(() => {
          const hz = Math.round(20 * 1000 ** limit((x - x0) / w, 0, 1));
          const gain = 12 - (24 * (y - y0)) / h - total(hz);
          selectedBand = b.length;
          f.filters.push(0);
          b.push([hz, limit(Math.round(gain * 10) / 10, -12, 12), 1.2]);
        });
      },
    });
    b.forEach(([z, g, q], i) => {
      let x = X(z),
        y = yAt(z);
      circle(x, y, 10, i === selectedBand ? blue : sel, hi, 1.5);
      mid(x, y + 4, i + 1, 12);
      hit(
        x - 13,
        y - 13,
        26,
        26,
        tr(
          "Drag to set frequency and gain. Scroll for Q.",
          "Geser untuk frekuensi dan gain. Gulir untuk Q.",
        ),
        () => {
          selectedBand = i;
          draw();
        },
        {
          cursor: "move",
          down: (sx, sy) => {
            stack();
            selectedBand = i;
            draw();
            return (a, b1) => {
              const hz = Math.round(
                20 * 1000 ** limit((x + a - sx - x0) / w, 0, 1),
              );
              b[i][0] = hz;
              const kind = f.filters[i];
              if (![1, 2, 4].includes(kind)) {
                const other = total(hz) - responseDb(hz, hz, b[i][1], q, kind);
                const target = limit(
                  12 - (24 * (y + b1 - sy - y0)) / h,
                  -12,
                  12,
                );
                const value = (target - other) * (kind >= 5 ? 2 : 1);
                b[i][1] = limit(Math.round(value * 10) / 10, -12, 12);
              }
              sync();
              draw();
            };
          },
          scroll: (d) =>
            transact(
              () =>
                (b[i][2] = limit(
                  +(q + d * 0.1).toFixed(1),
                  0.1,
                  f.filters[i] >= 5 ? 1.5 : 16,
                )),
            ),
          remove: () => {
            if (b.length > 1)
              transact(() => {
                f.filters.splice(i, 1);
                b.splice(i, 1);
              });
            else toast("Keep at least one band");
          },
          reset: () => transact(() => (b[i] = [z, 0, 1.2])),
        },
      );
    });
    field(330, 500, 135, 32, "Band " + (selectedBand + 1));
    hit(330, 500, 135, 32, "Band", () =>
      list(
        330,
        290,
        140,
        b.map((_, i) => "Band " + (i + 1)),
        selectedBand,
        (i) => (selectedBand = i),
      ),
    );
    ["Frequency", "Gain", "Q"].forEach((k, i) => {
      let x = 483 + i * 245,
        a = b[selectedBand],
        r = [ranges.Frequency, [-12, 12, 0.1, " dB"], ranges.Q][i];
      if (i === 1 && [1, 2, 4].includes(f.filters[selectedBand])) {
        text(x + 22, 521, "Gain   —", 14, mut);
        return;
      }
      if (i === 2 && f.filters[selectedBand] >= 5) r = [0.1, 1.5, 0.01];
      field(
        x,
        500,
        225,
        32,
        k + "   " + value(a[i], r),
        white,
        14,
        false,
        false,
      );
      hit(x, 500, 225, 32, help(k), () =>
        ask(k, a[i], (v) => transact(() => (a[i] = limit(v, r[0], r[1])))),
      );
    });
    return;
  }
  let n = b.length;
  let dx = w / n;
  for (let j = 0; j < n; j++) {
    const x = x0 + ((j + 0.5) * w) / n;
    s +=
      '<path d="M' +
      x +
      " " +
      y0 +
      "v" +
      h +
      '" stroke="#909cb451" stroke-dasharray="3 4"/>';
  }
  let curve = b
    .map((v, i) => {
      let x = x0 + (i + 0.5) * dx,
        y = y0 + h / 2 - (v * h) / 24;
      if (!i) return "M" + x + " " + y;
      let prev = y0 + h / 2 - (b[i - 1] * h) / 24;
      return (
        " C" +
        (x - 0.62 * dx) +
        " " +
        prev +
        " " +
        (x - 0.38 * dx) +
        " " +
        y +
        " " +
        x +
        " " +
        y
      );
    })
    .join("");
  path(
    curve +
      " L" +
      (x0 + w - w / (2 * n)) +
      " " +
      (y0 + h) +
      " H" +
      (x0 + w / (2 * n)) +
      "Z",
    "none",
    0,
    "url(#hold)",
  );
  path(curve, hi, 2.6);
  freq[f.eq].forEach((v, i) => {
    let x = x0 + ((i + 0.5) * w) / n,
      val = b[i],
      y = y0 + h / 2 - (val * h) / 24,
      t = v >= 1000 ? v / 1000 + "k" : v;
    circle(x, y, n === 15 ? 6 : 4, blk, hi, 2.5);
    mid(
      x,
      y - (n === 15 ? 15 : 12),
      (val > 0 ? "+" : "") + Number(val.toFixed(1)),
      n === 15 ? 13 : 10.5,
      white,
    );
    if (n === 15) mid(x, 530, t, 14);
    else {
      s += `<g transform="translate(${x + 5} 519) rotate(-48)">`;
      end(0, 0, t, 11.5);
      s += "</g>";
    }
    let edit = adjust(
      x - w / (2 * n),
      y0,
      w / n,
      h,
      v + " Hz",
      b,
      i,
      [-12, 12, 0.5, " dB"],
      0,
      "y",
    );
    hit(
      x - w / (2 * n),
      504,
      w / n,
      35,
      help(v + " Hz") + " · " + val + " dB",
      edit,
    );
  });
}
function drawRack() {
  let gs = groups[tab],
    a = active[tab],
    current = gs[a],
    selected = schema[f.types[current.slot]],
    id = selected.id,
    isSpace = tab === 4,
    multi = id === 3;
  rect(280, 268, 214, 276, blk, 7, "#55575b");
  const gap = opts.compact ? 166 : 0;
  rect(501, 268, 732 + gap, 276, blk, 7, "#424448");
  let drop = (g) => g.items.length > 1 || g.slot === 50;
  let short =
      (261 - 5 * (gs.length - 1) - gs.filter(drop).length * 31) / gs.length,
    yy = 274;
  gs.forEach((g, i) => {
    let slot = g.slot,
      v = f.on[slot],
      chosen = f.types[slot],
      has = drop(g),
      h = short + (has ? 31 : 0),
      y = yy;
    rect(
      286,
      y,
      202,
      h,
      i === a ? "url(#navy)" : blk,
      5,
      i === a ? "#225992" : line,
    );
    check(298, y + short / 2 - 10, v);
    text(
      329,
      y + short / 2 + 5,
      g.name,
      15.1,
      white,
      "start",
      i === a ? 700 : 400,
    );
    hit(
      288,
      y,
      36,
      short,
      tr("Toggle ", "Aktifkan atau matikan ") + g.name,
      () =>
        transact(() => {
          f.on[slot] = !v;
          active[tab] = i;
        }),
    );
    hit(325, y, 162, short, tr("Edit ", "Atur ") + g.name, () => {
      active[tab] = i;
      draw();
    });
    if (has) {
      let char = slot === 50,
        t = char ? voices[f.voice] : schema[chosen].choice;
      if (chosen === 3) t = "Multiband Comp.";
      field(321, y + short - 2, 158, 26, t, v ? white : mut, 13.1, i === a);
      hit(
        321,
        y + short - 2,
        158,
        26,
        tr("Select one effect", "Pilih satu efek"),
        () =>
          list(
            320,
            y + short + 27,
            240,
            char ? voices : g.items.map((o) => o.label),
            char ? f.voice : g.items.findIndex((o) => o.id === chosen),
            (idx) =>
              transact(() => {
                if (char) f.voice = idx;
                else f.types[slot] = g.items[idx].id;
                active[tab] = i;
              }),
          ),
      );
    }
    yy += h + 5;
  });
  if (multi)
    ["Low", "Mid", "High"].forEach((t, i) => {
      let x = 516 + i * 113;
      rect(x, 274, 103, 24, i === mb ? sel : blk, 4, i === mb ? blue : line);
      mid(x + 51, 291, t, 12, i === mb ? sky : white);
      hit(x, 274, 103, 24, help(t), () => {
        mb = i;
        draw();
      });
    });
  if (isSpace) {
    text(520, 291, "Master Wet/Dry", 13.5);
    slide(647, 286, 170, f.wet / 100);
    end(870, 291, f.wet + "%", 13.7, sky);
    let e = adjust(
      647,
      274,
      170,
      25,
      "Master Wet/Dry",
      f,
      "wet",
      percent,
      22,
      "x",
    );
    hit(819, 274, 50, 24, help("Master Wet/Dry"), e);
  }
  let params = selected.params,
    ar = multi && mb !== 1 ? f[mb ? "highBand" : "lowBand"] : f.params[id],
    num = params.length,
    cut = num <= 3 ? num : Math.ceil(num / 2);
  icon("RotateCcw", 912 + gap / 2, 286, 18, mut);
  hit(896 + gap / 2, 270, 32, 32, tr("Reset effect", "Atur ulang efek"), () =>
    transact(() => {
      params.forEach((p, i) => (ar[i] = p.def));
    }),
  );
  params.forEach(({ n, r, def }, i) => {
    let j = i < cut ? i : i - cut,
      count = i < cut ? cut : num - cut,
      W = Math.min(388, count * 143);
    let arr = multi && i === 0 ? f.params[3] : ar;
    onParam(
      n,
      arr,
      i,
      r,
      def,
      705 + gap / 4 - W / 2 + ((j + 0.5) * W) / count,
      num < 4
        ? isSpace
          ? 419
          : 405
        : i < cut
          ? multi || isSpace
            ? 366
            : 340
          : 476,
      num <= 3 ? 40 : multi || isSpace ? 29 : 33,
      f.on[current.slot] && !(id === 29 && f.voice === 0),
    );
  });
  if (!f.on[current.slot]) {
    text(923, 291, "Bypass", 12, mut);
  }
  if (!f.on[current.slot]) s += '<g opacity=".38">';
  let dyn = tab === 1,
    x = 965 + gap / 2,
    y = 307,
    w = (dyn ? 188 : 241) + gap / 2,
    h = 181;
  rect(x, y, w, h, "#05060a", 2, line);
  let vals =
    tab === 1 || tab === 4 ? [0, -12, -24, -36, -48, -60] : [12, 6, 0, -6, -12];
  vals.forEach((n, i) => {
    let z = y + (i * h) / (vals.length - 1);
    end(x - 7, z + 4, n, 12, mut);
    L(x, z, x + w, z, line);
  });
  let xs = dyn
    ? ["−60", "−48", "−36", "−24", "−12", "0"]
    : isSpace
      ? [0, 1, 2, 3, 4]
      : ["20", "100", "500", "2k", "10k", "20k"];
  xs.forEach((n, i) => {
    let z = x + (i * w) / (xs.length - 1);
    L(z, y, z, y + h, line);
    mid(z, y + h + 19, n, 11.5, mut);
  });
  mid(
    x + w / 2,
    533,
    dyn ? "Input (dB)" : isSpace ? "Time (s)" : "Frequency (Hz)",
    13,
  );
  mid(
    x + w / 2,
    291,
    dyn ? "Output (dB)" : isSpace ? "Level (dB)" : "Gain (dB)",
    12.5,
    mut,
  );
  let z = ar;
  function response(u) {
    if (dyn) {
      let d = u * 60 - 60,
        t = z[id === 3 ? 1 : 0],
        r = z[id === 3 ? 2 : 1];
      let out =
        id === 1
          ? d < t
            ? d - z[4]
            : d
          : id === 2
            ? d < t
              ? t + (d - t) * r
              : d
            : id === 4
              ? d + limit(t - d, -z[3], z[3])
              : id === 5
                ? Math.min(d + r, t)
                : d -
                  Math.max(0, d - t) * (1 - 1 / r) +
                  (id === 3 ? z[5] : z[5]);
      return (out + 60) / 60;
    }
    if (isSpace) {
      if (id <= 22)
        return (
          Math.pow(0.001, (u * 4) / z[id === 20 ? 0 : 1]) *
          (0.5 + 0.5 * Math.cos(150 * u))
        );
      if (id <= 25) {
        let p = (u * 4000) / z[0];
        return p < 1
          ? 0
          : Math.exp((-30 * p) % 30) *
              Math.pow(z[id === 23 ? 2 : 1] / 100, Math.floor(p) - 1);
      }
      return 0.5 + 0.32 * Math.sin(u * 12);
    }
    let g = Math.log10(Math.max(z[0], 20) / 20) / 3;
    return tab === 5
      ? 0.5 + Math.sin(40 * u) * 0.18 + 0.13 * Math.sin(57 * u)
      : 0.5 +
          (tab === 2 ? -0.32 : id === 16 ? z[1] / 24 : 0.21) *
            Math.exp(-(((u - g) * 10) ** 2));
  }
  path(
    Array.from({ length: 245 }, (_, i) => {
      let u = i / 244;
      return (
        (i ? "L" : "M") +
        (x + u * w) +
        " " +
        (y + h * (1 - limit(response(u), 0, 1)))
      );
    }).join(""),
    hi,
    2.6,
  );
  if (dyn) {
    mid(1196 + gap, 291, "GR (dB)", 12);
    rect(1176 + gap, 307, 13, 181, "#1b1c20", 1, line);
    s +=
      '<rect id="gr" x="' +
      (1176 + gap) +
      '" y="307" width="13" height="0" fill="#008aff"/>';
    [0, -6, -12, -18, -24, -30].forEach((n, i) =>
      text(1196 + gap, 311 + i * 36, n, 11, mut),
    );
  }
  if (!f.on[current.slot]) s += "</g>";
}

function saveAs(next, item = null) {
  dialog(
    item ? "Import Preset" : "Save New Preset",
    "Custom presets · " + custom.length,
    [
      [
        "Save",
        (v) => {
          if (
            !v ||
            ["Neutral", ...names, ...custom.map((c) => c.name)].some(
              (n) => n.toLowerCase() === v.toLowerCase(),
            )
          ) {
            toast("Use a unique preset name");
            return saveAs(next, item);
          }
          let state = dup(item?.state || f);
          custom.push({ name: v, state });
          if (!item) applyPreset(v, state);
          save();
          draw();
          next?.();
        },
      ],
    ],
    item?.name || "",
  );
}
function overwrite() {
  let c = custom.find((a) => a.name === preset);
  if (c) {
    c.state = dup(f);
    saved = dup(f);
    save();
    dismiss();
    draw();
    toast("Preset saved");
  }
}
function guard(next, exit = false) {
  if (!dirty() || !opts.confirmChange) return next();
  dialog(
    exit ? "Exit MicFX?" : "Save changes?",
    preset + " has unsaved changes.",
    [
      [
        exit ? "Discard & exit" : "Don’t Save",
        () => {
          if (exit) {
            f = dup(saved);
            save();
          }
          next();
        },
      ],
      [
        exit ? "Save & exit" : "Save & switch",
        () => {
          if (isUser()) {
            overwrite();
            next();
          } else saveAs(next);
        },
      ],
    ],
  );
}
function presetMenu() {
  popup(269, 110, 520, 575);
  let search = document.createElement("input");
  search.placeholder = "Search presets";
  menu.append(search);
  search.oninput = () => {
    for (let row of menu.querySelectorAll("[data-preset]"))
      row.style.display = row.dataset.preset.includes(
        search.value.toLowerCase(),
      )
        ? ""
        : "none";
  };
  let head = document.createElement("div");
  head.className = "category";
  menu.append(head);
  head.textContent = "Factory Presets";
  head.style.padding = "12px";
  const grid = document.createElement("div");
  grid.style.cssText = "display:grid;grid-template-columns:1fr 1fr";
  menu.append(grid);
  ["Neutral", ...names].forEach((n) => {
    let btn = act(
      n,
      () => {
        dismiss();
        guard(() => applyPreset(n, make(Math.max(0, names.indexOf(n)))));
      },
      preset === n ? "hot" : "",
      grid,
    );
    btn.dataset.preset = n.toLowerCase();
  });
  let div = document.createElement("div");
  div.className = "row";
  menu.append(div);
  let title = document.createElement("span");
  title.className = "group";
  title.style.flex = 1;
  title.textContent = "My Presets  " + custom.length;
  div.append(title);
  div.classList.add("preset-actions");
  act("Save New", () => saveAs(), "hot", div, "Plus");
  act("Export", () => { dismiss(); send("export", {name:preset, state:f}); }, "", div, "Share");
  act("Import", () => { dismiss(); send("import"); }, "", div, "Import");
  custom.forEach((c, i) => {
    let row = document.createElement("div");
    row.className = "row";
    menu.append(row);
    row.dataset.preset = c.name.toLowerCase();
    let sel = c.name === preset;
    act(
      c.name + (sel && dirty() ? " ★" : ""),
      () => {
        dismiss();
        if (!sel) guard(() => applyPreset(c.name, c.state));
      },
      sel ? "hot" : "",
      row,
    );
    act(
      "",
      overwrite,
      sel && dirty() ? "hot" : "",
      row,
      "Save",
      tr("Overwrite preset", "Simpan perubahan"),
    ).disabled = !sel || !dirty();
    act(
      "",
      () =>
        dialog(
          "Rename preset",
          "Choose a unique preset name.",
          [
            [
              "Rename",
              (v) => {
                if (
                  !v ||
                  [
                    "Neutral",
                    ...names,
                    ...custom.filter((k) => k !== c).map((u) => u.name),
                  ].some((x) => x.toLowerCase() === v.toLowerCase())
                )
                  return toast("Use a unique name");
                if (sel) preset = v;
                c.name = v;
                save();
                draw();
                presetMenu();
              },
            ],
          ],
          c.name,
        ),
      "",
      row,
      "Pencil",
      tr("Rename", "Ganti nama"),
    );
    act(
      "",
      () => {
        let fn = () => {
          custom.splice(i, 1);
          if (sel) {
            preset = "Unsaved preset";
            saved = make(0);
          }
          save();
          draw();
          presetMenu();
        };
        if (opts.confirmDelete)
          dialog("Delete preset?", c.name, [
            ["Cancel", () => {}],
            ["Delete", fn],
          ]);
        else {
          dismiss();
          fn();
        }
      },
      "",
      row,
      "Trash2",
      tr("Delete", "Hapus"),
    );
  });
  menu.append(head, grid);
  search.focus();
}
function devices(k, x, y) {
  let d = device[k === "input" ? "input" : "output"]?.list || [],
    ids = ["", ...d.map((v) => v[0])];
  list(
    x,
    k === "input" && y === 726 ? 726 - Math.min(470, ids.length * 42 + 20) : y,
    383,
    ["Default Communications", ...d.map((v) => v[1])],
    ids.indexOf(opts[k]),
    (i) => {
      if (k === "monitor") listen = false;
      opts[k] = ids[i];
      if (k === "input") opts.channel = 0;
      sync();
    },
  );
}
function chooseVisual(x, y) {
  list(x, y, 233, visuals, opts.vis, (i) => {
    opts.vis = i;
    save();
  });
}
function set(k, v) {
  opts[k] = v;
  if (k === "startup") send("startup", v);
  if (["tray", "top", "close", "hot"].includes(k)) setWindow(k === "hot");
  sync();
  draw();
}
function hamburger() {
  popup(21, 55, 316, 330);
  const entries = [
    ["Save New Preset", "SquarePlus", () => saveAs()],
    ["Auto Gain Calibration", "Mic", calibrate],
    ["Visualizer", "AudioLines", () => chooseVisual(323, 132)],
    [
      "Settings",
      "Settings",
      () => list(321, 183, 252, settingsNames, settings, (i) => (settings = i)),
    ],
    [
      "About MicFX",
      "Info",
      () =>
        dialog(
          "MicFX 0.7.2 beta",
          "Windows x64 · Rust · WASAPI · WebView2\nLocal processing. See NOTICE for licenses.",
          [["Close", () => {}]],
        ),
    ],
    ["Exit", "LogOut", exitApp],
  ];
  entries.forEach(([n, k, fn], i) => {
    if (i === 1 || i === 4) menu.append(document.createElement("hr"));
    let b = act(n, fn, "", menu, k);
    if (i === 2 || i === 3)
      b.insertAdjacentHTML("beforeend", '<span class="right">›</span>');
    if (i < 2 && off) b.disabled = true;
  });
}
function exitApp() {
  held = null;
  dismiss();
  save();
  send("exit");
}
function back() {
  settings = -1;
  draw();
}
function drawSettings() {
  let i = settings;
  let item = (x, y, k, key, optsList, vals) => {
    let v = opts[key];
    text(x, y, k, 15);
    if (typeof v === "boolean") {
      toggle(x + 376, y - 5, v);
      hit(x, y - 25, 415, 37, help(k), () => set(key, !v));
      return;
    }
    let ix = optsList ? (vals ? vals.indexOf(v) : v) : 0,
      d = device[key === "input" ? "input" : "output"]?.list;
    let label = optsList
      ? optsList[ix] || optsList[0]
      : !v
        ? "Default Communications"
        : d?.find((o) => o[0] === v)?.[1] || "Disconnected";
    field(x + 177, y - 23, 238, 34, clip(label, 26), white, 13.4);
    hit(x + 177, y - 23, 238, 34, help(k) + " · " + label, () => {
      if (!optsList) devices(key, x + 170, y + 12);
      else
        list(x + 177, y + 13, 244, optsList, ix, (j) =>
          set(key, vals ? vals[j] : j),
        );
    });
  };
  if (i === 0) {
    item(321, 313, "Input", "input");
    const route = virtualRoute();
    text(321,374,"Output Device",15);
    field(498,351,238,34,clip(route.label,26),white,13.4);
    hit(498,351,238,34,tr("Select a virtual playback device","Pilih perangkat pemutaran virtual")+" · "+route.label,()=>{
      if (!route.choices.length) return toast(tr("No supported virtual device detected","Perangkat virtual belum terdeteksi"));
      list(470,488,540,route.choices.map(c=>c.label),route.choices.findIndex(c=>c.key===opts.outputDevice),
        j=>set("outputDevice",route.choices[j].key));
    });
    text(321,496,"Virtual Mic",15);
    toggle(697,491,route.on);
    hit(321,471,415,37,tr("Send microphone audio to Output Device","Kirim suara mikrofon ke Output Device"),()=>{
      if (!route.paired && !route.on) return toast(tr("Choose an available output","Pilih output yang tersedia"));
      set("output",route.on ? "off" : "on");
    });
    item(321, 435, "Input Channel", "channel", [
      "Auto",
      ...Array.from({ length: channels }, (_, k) => "Channel " + (k + 1)),
    ]);
    item(792, 313, "Monitor Device", "monitor");
    text(792, 374, "Monitor Volume", 15);
    slide(971, 369, 168, opts.volume / 100);
    end(1206, 374, opts.volume + "%", 15, sky);
    adjust(
      971,
      351,
      168,
      36,
      "Monitor Volume",
      opts,
      "volume",
      percent,
      75,
      "x",
      false,
    );
    item(792, 435, "Monitor on Startup", "monitorBoot");
    L(321,533,1205,533);
    const status = !route.paired ? tr("Output unavailable. Choose a virtual device or install VB-CABLE.", "Output tidak tersedia. Pilih perangkat virtual atau pasang VB-CABLE.")
      : !route.on ? tr("Virtual microphone off", "Mikrofon virtual nonaktif")
      : !resolved(device.input,opts.input) ? tr("Choose a physical microphone", "Pilih mikrofon fisik")
      : route.name ? tr("Mic input in other apps · ", "Input mikrofon di aplikasi lain · ") + clip(route.name,49)
      : tr("Choose the matching recording device in the receiving app.", "Pilih input yang sesuai di aplikasi tujuan.");
    icon("Info",333,562,20,sky);
    text(355,568,status,15,mut);
  }
  if (i === 1) {
    item(321, 315, "Audio Performance", "mode", [
      "Auto",
      "Live",
      "Balanced",
      "Studio",
      "Custom",
    ]);
    if (opts.mode === 4)
      item(
        321,
        373,
        "Buffer",
        "buffer",
        [
          "128 samples",
          "256 samples",
          "512 samples",
          "1024 samples",
          "2048 samples",
        ],
        [128, 256, 512, 1024, 2048],
      );
    else {
      text(321, 373, "Requested buffer", 15);
      end(
        736,
        373,
        opts.mode
          ? [0, 256, 768, 2048][opts.mode] + " samples"
          : "Device default × 2",
        15,
        sky,
      );
    }
    item(321, 431, "Clipping Indicator", "clip");
    text(
      321,
      508,
      tr(
        "Windows may adjust the requested buffer.",
        "Windows dapat menyesuaikan ukuran buffer.",
      ),
      14,
      mut,
    );
    rect(792, 290, 412, 240, "#101318", 7, line);
    text(814, 321, "Audio engine", 17);
    ["Sample rate", "Estimated latency", "Audio thread load"].forEach(
      (n, j) => {
        let y = 370 + 50 * j;
        text(814, y, n, 15, mut);
        s += '<g id="stat' + j + '">';
        end(1180, y, j ? "—" : "48 kHz", 16, sky);
        s += "</g>";
      },
    );
  }
  if (i === 2) {
    item(
      321,
      316,
      "Recording Format",
      "bits",
      ["WAV · 16-bit", "WAV · 24-bit", "WAV · 32-bit float"],
      [16, 24, 32],
    );
    text(792, 316, "Sample Rate", 15);
    end(1206, 316, "48 kHz", 16, sky);
    text(320, 376, "Recording Location", 15);
    field(512, 349, 692, 40, clip(opts.dir, 73), white, 15, false, false);
    icon("FolderOpen", 1179, 369, 21, sky);
    hit(512, 349, 692, 40, opts.dir, () => send("folder"));
  }
  if (i === 3) {
    text(320, 316, "Global Mute Shortcut", 16);
    button(982, 293, 108, "Default");
    hit(982, 293, 108, 36, "Ctrl + Shift + M", () => {
      opts.mods = 6;
      opts.key = 77;
      set("hot", "Ctrl + Shift + M");
    });
    if (hotError) {
      button(1102, 293, 94, "Retry");
      hit(1102, 293, 94, 36, "Retry", () => setWindow(true));
    }
    field(550, 290, 260, 39, opts.hot, white, 15, false, false);
    button(839, 293, 124, "Change");
    hit(548, 290, 418, 40, help("Mute Shortcut"), () => {
      dialog(
        "Change Mute Shortcut",
        "Press a combination with Ctrl, Shift or Alt, or F1–F11.",
        [["Cancel", () => {}]],
      );
      hook = (e) => {
        let c = e.keyCode;
        if (
          !(
            (c >= 65 && c <= 90) ||
            (c >= 48 && c <= 57) ||
            (c >= 112 && c <= 122)
          )
        )
          return;
        let mods =
          (e.altKey ? 1 : 0) + (e.ctrlKey ? 2 : 0) + (e.shiftKey ? 4 : 0);
        if (!mods && c < 112) return;
        let name = [
          e.ctrlKey ? "Ctrl" : "",
          e.altKey ? "Alt" : "",
          e.shiftKey ? "Shift" : "",
          e.key.toUpperCase(),
        ]
          .filter(Boolean)
          .join(" + ");
        dialog("Change Mute Shortcut", name, [
          [
            "Save",
            () => {
              opts.mods = mods;
              opts.key = c;
              set("hot", name);
            },
          ],
        ]);
      };
    });
    text(
      321,
      355,
      hotError ||
        tr("Works outside MicFX.", "Tetap berfungsi saat aplikasi lain aktif."),
      14,
      mut,
    );
    L(321, 380, 1207, 380);
    item(321, 433, "Windows Notifications", "alerts");
    text(
      321,
      474,
      tr(
        "Show a notification on mute and unmute.",
        "Tampilkan notifikasi saat mute dan unmute.",
      ),
      14,
      mut,
    );
    text(321, 532, "Hold to Bypass Active Tab", 15);
    field(550, 506, 260, 39, opts.holdLabel, white, 15, false, false);
    button(839, 509, 124, "Change");
    hit(548, 506, 418, 40, "Hold to compare · MicFX window only", () => {
      dialog(
        "Hold to Bypass Active Tab",
        "Press a single letter, number or bracket. Works while MicFX has focus.",
        [["Cancel", () => {}]],
      );
      hook = (e) => {
        if (
          e.repeat ||
          e.metaKey ||
          e.ctrlKey ||
          e.shiftKey ||
          e.altKey ||
          !/^(Key[A-Z]|Digit[0-9]|BracketRight|BracketLeft)$/.test(e.code)
        )
          return;
        const key = e.key.toUpperCase(),
          code = e.code;
        dialog("Hold to Bypass Active Tab", key, [
          ["Cancel", () => {}],
          [
            "Save",
            () => {
              opts.holdLabel = key;
              opts.holdCode = code;
              save();
              draw();
            },
          ],
        ]);
      };
    });
  }
  if (i === 4) {
    item(321, 308, "Tooltip Language", "lang", ["English", "Bahasa Indonesia"]);
    [
      ["Start with Windows", "startup"],
      ["Minimize to System Tray", "tray"],
      ["Close to Tray", "close"],
      ["Always on Top", "top"],
    ].forEach(([k, v], j) => item(321, 361 + 50 * j, k, v));
    [
      ["Remember Last Preset", "remember"],
      ["Remember Last FX State", "power"],
      ["Remember Mute State", "silence"],
      ["Confirm Delete Preset", "confirmDelete"],
      ["Confirm Unsaved Changes", "confirmChange"],
    ].forEach(([k, v], j) => item(790, 308 + 46 * j, k, v));
  }
}
const profiles = [
  "Natural",
  "Deep & Clear",
  "Broadcast",
  "Voice Over",
  "Live Vocal",
  "Streaming",
];
let wizard = null;
function showSetup(j = 1) {
  dismiss();
  wizard = { j, step: 0 };
  draw();
}
function exitSetup() {
  wizard = null;
  dismiss();
  draw();
}
function drawSetup() {
  const { step: n, j } = wizard;
  s = defs;
  hits = [];
  offsetX = offsetY = 0;
  layoutX = 1;
  rect(0, 0, 240, 724, "#080a1066");
  L(240, 0, 240, 724, line);
  logo(53, 34, 0.85);
  hit(180, 0, 847, 34, "Move window", () => {}, { drag: true, cursor: "move" });
  icon("ArrowLeft", 34, 101, 20, sky);
  text(58, 107, "Back to Effects", 15, sky, "start", 600);
  hit(15, 80, 210, 43, "Back to Effects", exitSetup);
  rect(14, 145, 212, 45, "#ffffff14", 11);
  icon("Star", 36, 167, 20, sky);
  text(57, 173, "Smart Calibration", 15, white, "start", 600);
  text(26, 239, "SESSION", 12, mut, "start", 600);
  [
    "Voice Profile",
    "Room Noise",
    "Normal Voice",
    "Loud Voice",
    "Results",
  ].forEach((t, k) => {
    let y = 277 + k * 54;
    if (k < 4) L(39, y + 14, 39, y + 40, k < n ? blue : line);
    circle(39, y, 13, k < n ? sel : k === n ? sky : line);
    if (k < n) icon("Check", 39, y, 16, sky);
    else mid(39, y + 5, k + 1, 13, k === n ? blk : mut, 600);
    text(63, y + 5, t, 14, k === n ? white : mut, "start", k === n ? 600 : 400);
    if (k > 0 && k < 4) end(219, y + 5, k === 2 ? "10s" : "5s", 12, mut);
  });
  function btn(x, y, w, label, fn, on = false) {
    rect(x, y, w, 42, on ? "#237be4" : "#ffffff12", 11);
    mid(x + w / 2, y + 26, label, 14, white, 600);
    hit(x, y, w, 42, label, fn);
  }
  ["input", "monitor"].forEach((key, k) => {
    let x = 279 + k * 315,
      dev = key === "input" ? device.input : device.output;
    let label =
      dev.list?.find((a) => a[0] === resolved(dev, opts[key]))?.[1] ||
      "Default Communications";
    rect(x, 17, 299, 41, "#ffffff10", 21);
    icon(k ? "Headphones" : "Mic", x + 26, 37, 19, mut);
    text(x + 47, 42, clip(label, 26), 14);
    if (!n) {
      icon("ChevronDown", x + 275, 37, 17, mut);
      hit(x, 17, 299, 41, key, () => devices(key, x, 62));
    }
  });
  icon("Mic", 1057, 33, 23);
  icon("Power", 1102, 33, 28, blue);
  icon("Minus", 1175, 33);
  icon("X", 1220, 33);
  hit(1035, 10, 43, 46, "Mute", () => {
    exitSetup();
    setMute();
  });
  hit(1080, 10, 43, 46, "FX Power", () => {
    exitSetup();
    switchPower();
  });
  ["min", "close"].forEach((k, i) =>
    hit(1154 + i * 45, 10, 42, 46, k, () => {
      exitSetup();
      save();
      send(k);
    }),
  );
  text(
    280,
    113,
    "SMART CALIBRATION     /     0" + (n + 1) + "   OF   05",
    13,
    sky,
    "start",
    600,
  );
  text(
    278,
    170,
    [
      "Choose your sound",
      "Stay quiet for 5 seconds",
      "Speak at your normal volume",
      "Project your voice",
      "Your voice profile is ready",
    ][n],
    37,
    white,
    "start",
    600,
  );
  text(
    280,
    208,
    [
      "Choose a starting point. We’ll listen to your room and voice for 20 seconds.",
      "Keep your usual setup. We’ll measure the background noise around your microphone.",
      "Read the line below at your usual pace. Keep the microphone at the same distance.",
      "Speak a little louder than usual for 5 seconds. There’s no need to shout.",
      "Compare the same recording with and without the suggested settings.",
    ][n],
    16,
    mut,
  );
  rect(0, 724, 1250, 66, "#07080b");
  L(0, 724, 1250, 724, line);
  text(
    26,
    762,
    n > 0 && n < 4 ? "Calibration in progress" : "Processed on this device",
    14,
    mut,
  );
  if (n === 0) {
    profiles.forEach((a, k) => {
      let x = 280 + (k % 3) * 315,
        y = 258 + Math.floor(k / 3) * 159;
      rect(
        x,
        y,
        297,
        141,
        k === j ? "#1a304c" : "#1c1f28",
        15,
        k === j ? sky : "#ffffff10",
      );
      icon(
        [
          "AudioLines",
          "SlidersHorizontal",
          "Mic",
          "Headphones",
          "Star",
          "Gauge",
        ][k],
        x + 33,
        y + 31,
        24,
        k === j ? sky : mut,
      );
      if (k === j) icon("Check", x + 264, y + 29, 22, sky);
      text(x + 21, y + 79, a, 20, white, "start", 600);
      text(
        x + 21,
        y + 110,
        [
          "Keep your natural tone",
          "Warm lows and crisp detail",
          "Full, even speech",
          "Clean, focused narration",
          "Preserve vocal dynamics",
          "Clear speech over game audio",
        ][k],
        14,
        mut,
      );
      hit(x, y, 297, 141, a, () => {
        wizard.j = k;
        draw();
      });
    });
    icon("Info", 292, 616, 20, mut);
    text(
      315,
      621,
      "Your original preset stays unchanged. Samples are kept in memory only.",
      15,
      mut,
    );
    btn(1010, 736, 197, "Start Calibration", () => beginCalibration(j), true);
  } else if (n < 4) {
    text(280, 289, profiles[j], 18, white, "start", 600);
    s += '<g id="calMeter"></g>';
    text(
      280,
      540,
      n === 1 ? "ROOM LEVEL" : "READ ALOUD",
      12,
      mut,
      "start",
      600,
    );
    if (n > 1)
      text(
        280,
        585,
        n === 2
          ? "“Pagi ini aku mencoba mikrofon dengan suara yang santai dan jelas.”"
          : "“Halo semuanya, selamat datang di acara hari ini!”",
        22,
        white,
        "start",
        600,
      );
    text(
      280,
      648,
      [
        "",
        "Listening for steady noise from fans, AC and other devices.",
        "Keep talking until the timer ends.",
        "We’re checking the level of your louder words.",
      ][n],
      15,
      mut,
    );
    btn(909, 736, 136, "Cancel", exitSetup);
    btn(1058, 736, 151, "Retry Step", () => {
      let start = [0, 0, 5, 15][n];
      cal.started = Date.now();
      cal.last = start;
      cal.retry = start;
      cal.levels = cal.levels.slice(0, start * 20);
      if (n === 1) cal.room = [];
      if (n <= 2) {
        cal.normal = [];
        cal.voice = 0;
      }
      cal.peak = cal.voice;
      send("sample", { retry: start * 48000 });
    });
  } else {
    const a = wizard.result;
    rect(280, 244, 928, 105, "#ffffff0c", 15);
    function play(label) {
      if (!resolved(device.output, opts.monitor))
        return toast("No monitor device");
      wizard.play = label;
      send(
        "sample",
        label === "Stop"
          ? "stop"
          : { patch: label === "Enhanced" ? signal(a) : null },
      );
      draw();
    }
    btn(
      300,
      275,
      114,
      "Original",
      () => play("Original"),
      wizard.play === "Original",
    );
    btn(
      424,
      275,
      128,
      "Enhanced",
      () => play("Enhanced"),
      wizard.play === "Enhanced",
    );
    btn(563, 275, 82, "Stop", () => play("Stop"));
    wizard.levels.slice(100).forEach((v, k) => {
      let h = limit(v * 185, 1, 34);
      rect(675 + k * 1.38, 296 - h, 1, 2 * h, sky);
    });
    end(1185, 302, "0:15", 15);
    text(280, 398, profiles[j], 22, white, "start", 600);
    end(1205, 398, "Suggested settings", 14, mut);
    [
      "Input Gain",
      "Output Gain",
      "Low Cut",
      "Noise Reduction",
      "Gate Threshold",
      "Compressor Threshold",
      "Compressor Ratio",
      "De-Esser",
      "Equalizer",
      "Limiter Ceiling",
    ].forEach((a1, k) => {
      let x = k < 5 ? 280 : 767,
        y = 450 + (k % 5) * 46;
      L(x, y - 29, x + 438, y - 29, line);
      text(x, y, a1, 15, mut);
      end(
        x + 438,
        y,
        [
          a.b[0] + " dB",
          a.b[1] + " dB",
          a.b[2] + " Hz",
          a.params[6][0] + "%",
          a.params[1][0] + " dB",
          a.params[0][0] + " dB",
          a.params[0][1] + ":1",
          "6.5 kHz",
          "Vocal EQ",
          "−1 dB",
        ][k],
        15,
        white,
        600,
      );
    });
    text(
      280,
      684,
      "Preview plays through Monitor Device. Use headphones.",
      14,
      mut,
    );
    const apply = () => {
      exitSetup();
      transact(() => {
        f = dup(a);
        selectedBand = 0;
      });
    };
    btn(690, 736, 150, "Recalibrate", () => showSetup(j));
    btn(852, 736, 165, "Save as Preset", () => {
      apply();
      saveAs();
    });
    btn(1029, 736, 181, "Apply Settings", apply, true);
  }
  controls.innerHTML = s;
}
function updateMeter(v, seconds) {
  const n = wizard.step,
    start = [0, 0, 5, 15][n],
    endTime = [0, 5, 15, 20][n],
    elapsed = seconds - start,
    p = limit(elapsed / (endTime - start), 0, 1);
  let old = s;
  s = "";
  end(
    1204,
    289,
    "00:" + String(Math.ceil(endTime - seconds)).padStart(2, "0") + " left",
    17,
    sky,
    600,
  );
  for (let k = 0; k < 230; k++) {
    let val =
        cal.levels[Math.floor(20 * (start + ((endTime - start) * k) / 230))] ||
        0,
      h = limit(val * 345, 1.2, 67);
    rect(281 + k * 4, 386 - h, 2.5, 2 * h, k < 230 * p ? sky : line, 1);
  }
  L(280, 482, 1204, 482, line, 4);
  L(280, 482, 280 + 924 * p, 482, sky, 4);
  circle(280 + 924 * p, 482, 6, white);
  if (n === 1)
    text(
      280,
      587,
      Math.round(20 * Math.log10(Math.max(0.00001, v.rms))) + " dBFS",
      31,
      white,
      "start",
      600,
    );
  $("calMeter").innerHTML = s;
  s = old;
}

function calibrate() {
  showSetup();
}
function beginCalibration(j) {
  if (!resolved(device.input, opts.input))
    return toast("Connect a microphone first");
  if (record || mute || listen)
    return toast("Stop recording, turn off Monitor and unmute first.");
  if (opts.bypass.includes("1"))
    return toast("Restore bypassed tabs before calibrating.");
  wizard.step = 1;
  draw();
  cal = {
    j,
    started: Date.now(),
    levels: [],
    room: [],
    normal: [],
    peak: 0,
    voice: 0,
    id: resolved(device.input, opts.input),
  };
  $("progress").hidden = true;
  send("sample", "start");
}
function measure(v) {
  if (mute || !enabled || cal.id !== resolved(device.input, opts.input)) {
    exitSetup();
    return toast("Calibration interrupted");
  }
  const seconds = (v.frames || 0) / 48000;
  if (cal.retry != null) {
    if (seconds > cal.retry + 1) return;
    cal.retry = null;
  }
  let stage = seconds < 5 ? 0 : seconds < 15 ? 1 : 2;
  if (wizard.step !== stage + 1) {
    wizard.step = stage + 1;
    draw();
  }
  cal.levels[Math.floor(seconds * 20)] = v.rms;
  updateMeter(v, seconds);
  if (stage === 0) cal.room.push(v.rms);
  else {
    cal.peak = Math.max(cal.peak, v.raw);
    if (stage === 1) {
      cal.normal.push(v.rms);
      cal.voice = Math.max(cal.voice, v.raw);
    }
  }
  if (seconds < 20) return;
  let { j, room, normal, peak, voice } = cal;
  if (!normal.length || !room.length || voice < 0.004 || peak >= 0.999) {
    exitSetup();
    return toast(
      peak >= 0.999
        ? "Input clipping. Lower the physical mic gain and retry."
        : "Not enough voice detected. Try again.",
    );
  }
  const db = (x) => 20 * Math.log10(Math.max(0.00001, x)),
    pct = (a, p) => db(a.sort((a, b) => a - b)[Math.floor(a.length * p)]);
  let floor = pct(room, 0.75),
    talk = pct(normal, 0.82);
  if (talk - floor < 6) {
    exitSetup();
    return toast("Voice too close to room noise. Move closer and retry.");
  }
  let a = make([0, 1, 16, 2, 8, 19][j]);
  let gain = limit(Math.round(-9 - db(peak)), -18, 18),
    th = limit(Math.round(floor + gain + 7), -65, -30),
    co = limit(Math.round(talk + gain), -38, -12),
    ratio = j === 4 ? 2 : db(peak) - talk > 16 ? 4 : 3;
  let strength = limit(Math.round(65 - (talk - floor)), 5, 55);
  a.b[0] = gain;
  a.b[1] = 0;
  a.b[2] = [55, 70, 80, 75, 65, 85][j];
  a.on[10] = a.on[11] = a.on[13] = a.on[20] = a.on[21] = true;
  a.types[10] = 1;
  a.types[11] = 0;
  a.types[13] = 5;
  a.types[20] = 6;
  a.params[1][0] = th;
  a.params[0][0] = co;
  a.params[0][1] = ratio;
  a.params[6][0] = strength;
  a.params[8][0] = 6500;
  a.params[5][0] = -1;
  wizard.result = a;
  wizard.levels = cal.levels;
  wizard.step = 4;
  cal = null;
  review = true;
  draw();
}
let review = false,
  hotError = "";
function meter(v) {
  level = v;
  let now = Date.now();
  if (cal) measure(v);
  if (wizard && !cal) return;
  if (cal && Date.now() - cal.started > 30000) {
    exitSetup();
    toast("Calibration timed out. Check your microphone.");
  }
  if (v.raw >= 0.999 || v.peak >= 1) clipAt = now + 850;
  $("clip").hidden = !(opts.clip && now < clipAt);
  $("clip").textContent = v.raw >= 0.999 ? "Input clipping" : "Peak warning";
  if ($("eqSpectrum"))
    $("eqSpectrum").setAttribute(
      "d",
      "M333 464 " +
        (v.fft || [])
          .slice(0, 97)
          .map(
            (z, j) =>
              "L" +
              (333 + (j * (opts.compact ? 1051 : 885)) / 96) +
              " " +
              (464 - 140 * limit((z + 90) / 90, 0, 1)),
          )
          .join(" ") +
        " V464 Z",
    );
  if ($("gr")) $("gr").setAttribute("height", limit(v.gr * 6, 0, 181));
  if ($("stat1")) {
    $("stat1").firstChild.textContent = "~" + v.lat.toFixed(1) + " ms";
    $("stat2").firstChild.textContent = v.busy.toFixed(1) + "%";
  }
  if ($("timer")) $("timer").firstChild.textContent = duration();
  visual(v);
}
function visual(v = {}) {
  const canvas = $("vis"),
    w = parseFloat(canvas.style.width) || 931,
    h = 127,
    ratio = Math.min(3, Math.max(1, devicePixelRatio * scale)),
    m = opts.vis;
  if (
    canvas.width !== Math.round(w * ratio) ||
    canvas.height !== Math.round(h * ratio)
  ) {
    canvas.width = Math.round(w * ratio);
    canvas.height = Math.round(h * ratio);
  }
  const c = canvas.getContext("2d");
  c.setTransform(canvas.width / w, 0, 0, canvas.height / h, 0, 0);

  c.clearRect(0, 0, w, h);
  c.fillStyle = c.strokeStyle = enabled ? blue : dim;
  let arr = v.wave || [];
  if (m === 0) {
    for (let i = 0; i < 205; i++) {
      let a = limit(
        (Math.abs(arr[Math.floor((i * arr.length) / 205)] || 0) / 2048) * 133,
        1,
        59,
      );
      c.fillRect(3 + (i * (w - 8)) / 205, h / 2 - a, 2.5, 2 * a);
    }
  } else if (m === 4) {
    c.lineWidth = 1.7;
    c.beginPath();
    arr.forEach((v, i) =>
      c.lineTo((i * w) / arr.length, h / 2 + (v / 2048) * 61),
    );
    c.stroke();
  } else if (m === 1) {
    let fft = v.fft || [];
    fft.forEach((a, i) => {
      let z = limit((a + 84) / 84, 0, 1) * (h - 6);
      c.fillRect(
        6 + ((w - 12) * i) / fft.length,
        h - z,
        (w - 12) / fft.length - 2,
        z,
      );
    });
  } else {
    c.font = "500 15px Poppins, sans-serif";
    c.textBaseline = "middle";
    const vu = m === 2,
      left = 116,
      right = w - 118,
      segments = 90,
      step = (right - left) / segments;
    (vu ? ["Input", "Output"] : ["Momentary", "Integrated"]).forEach(
      (name, j) => {
        const y = 39 + j * 48,
          val = vu ? v.vu?.[j] : j ? v.i : v.m,
          z = Number.isFinite(val) ? val : -100;
        c.fillStyle = white;
        c.textAlign = "left";
        c.fillText(name, 3, y);
        c.textAlign = "right";
        c.fillText(
          (z < -95 ? "−∞" : z.toFixed(1)) + (vu ? " VU" : " LUFS"),
          w - 4,
          y,
        );
        const frac = limit((z + 60) / (vu ? 66 : 60), 0, 1);
        for (let k = 0; k < segments; k++) {
          c.fillStyle = k / segments < frac ? hi : "#ffffff14";
          c.fillRect(left + step * k, y - 6, step - 2, 12);
        }
      },
    );
  }
}
function duration() {
  return record
    ? new Date(Math.max(0, Date.now() - record)).toISOString().slice(11, 19)
    : "00:00:00";
}
function message(v) {
  switch (v.event) {
    case "init":
      if (!ready) init(v);
      $("startup").hidden = true;
      break;
    case "channels":
      channels = v.n;
      if (opts.channel > channels) {
        opts.channel = 0;
        config();
      }
      if (settings === 0) draw();
      break;
    case "devices": {
      let old = resolved(device.output, opts.monitor),
        before = resolved(device.input, opts.input);
      device = v;
      if (old && old !== resolved(device.output, opts.monitor)) {
        listen = false;
        toast("Monitor disconnected. Monitoring stopped.");
      }
      if (before && !resolved(v.input, opts.input))
        toast("Microphone disconnected");
      if (ready) {
        config();
        draw();
      }
      break;
    }
    case "hotready":
      hotError = "";
      draw();
      break;
    case "hotfail":
      hotError = v.key
        ? "New shortcut unavailable. Previous shortcut restored."
        : "Global shortcut unavailable. Close conflicting apps and retry.";
      if (v.key) {
        opts.mods = v.mods;
        opts.key = v.key;
        opts.hot = [
          v.mods & 2 ? "Ctrl" : "",
          v.mods & 1 ? "Alt" : "",
          v.mods & 4 ? "Shift" : "",
          v.key >= 112 ? "F" + (v.key - 111) : String.fromCharCode(v.key),
        ]
          .filter(Boolean)
          .join(" + ");
        save();
      }
      draw();
      break;
    case "error":
      toast(v.text, 5600);
      break;
    case "togglePower":
      if (wizard) exitSetup();
      switchPower();
      break;
    case "toggleMute":
      if (wizard) exitSetup();
      setMute();
      break;
    case "exit":
      exitApp();
      break;
    case "meter":
      meter(v);
      break;
    case "rec":
      record = v.active ? Date.now() : 0;
      recPath = v.path;
      toast(v.error || (record ? "Recording WAV" : "Saved · " + recPath), 4000);
      if (v.error) send("stop");
      draw();
      break;
    case "saved":
      toast("Preset exported");
      break;
    case "folder":
      set("dir", v.path);
      break;
    case "import":
      try {
        saveAs(null, {
          name: String(v.item.name).slice(0, 32),
          state: validate(v.item.state),
        });
      } catch (e) {
        toast("Invalid MicFX preset");
      }
      break;
  }
}
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    clearHold();
    if (!shade.hidden || !menu.hidden) cancel();
    else if (wizard) exitSetup();
    else if (settings >= 0) back();
    return;
  }
  if (hook) {
    e.preventDefault();
    hook(e);
    return;
  }
  if (
    !wizard &&
    e.code === opts.holdCode &&
    !e.altKey &&
    !e.ctrlKey &&
    !e.shiftKey &&
    !e.metaKey &&
    shade.hidden &&
    menu.hidden &&
    settings < 0 &&
    enabled &&
    !drag &&
    !e.target.matches("input,textarea")
  ) {
    e.preventDefault();
    if (!e.repeat && !isBypassed(tab) && held === null) {
      held = tab;
      config();
      draw();
    }
    return;
  }
  if (!menu.hidden) return;
  if (e.key === "Enter" && !$("edit").hidden && !shade.hidden) {
    $("actions").lastChild.click();
    return;
  }
  if (!shade.hidden) return;
  let h = hits[e.target.dataset?.h];
  if (h && ["Enter", " "].includes(e.key)) {
    e.preventDefault();
    h.fn();
  }
  if (
    h?.scroll &&
    ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.key) &&
    enabled
  )
    h.scroll(["ArrowRight", "ArrowUp"].includes(e.key) ? 1 : -1);
  if (!wizard && enabled && e.ctrlKey && e.key === "s") {
    e.preventDefault();
    isUser() ? overwrite() : saveAs();
  }
});
if (bridge) {
  bridge.addEventListener("message", (e) => message(e.data));
  draw();
  const askReady = () => {
    if (!ready) send("ready", 1);
  };
  if (document.readyState === "complete") askReady();
  else window.addEventListener("load", askReady, { once: true });
  let attempts = 0;
  const retry = setInterval(() => {
    if (ready) return clearInterval(retry);
    if (++attempts > 14) {
      clearInterval(retry);
      window.mfxIssue("No reply from Windows audio host");
      return;
    }
    askReady();
  }, 650);
} else {
  init({ dir: "Documents/MicFX/Recordings" });
  $("startup").hidden = true;
  toast("UI test only · Windows audio engine not connected");
}
