const fs = require("fs"),
  p = __dirname + "/";
const read = (x) => fs.readFileSync(p + x, "utf8");
const scripts = ["draw", "state", "ui", "hints"]
  .map((s) => read(s + ".js"))
  .join("\n");
let html = read("index.html")
  .replace(
    "FONT400",
    fs.readFileSync(p + "poppins-latin-400-normal.woff2").toString("base64"),
  )
  .replace(
    "FONT600",
    fs.readFileSync(p + "poppins-latin-600-normal.woff2").toString("base64"),
  )
  .replace("ICONDATA", () => read("icons.json"))
  .replace("// SOURCE", () => scripts);
fs.writeFileSync(p + "ui.html", html);
