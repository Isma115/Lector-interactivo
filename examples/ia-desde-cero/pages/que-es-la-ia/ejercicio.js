// Ejercicio 1: regla manual frente a umbral aprendido (perros y gatos por peso).
const SVGNS = "http://www.w3.org/2000/svg";
const plot = document.getElementById("plot");
const slider = document.getElementById("umbral");
const sliderValue = document.getElementById("umbralValor");
const resultado = document.getElementById("resultado");

const W_MIN = 0, W_MAX = 30;
const PAD = { left: 46, right: 16, top: 16, bottom: 40 };
const W = 560, H = 300;
const xFor = (weight) => PAD.left + (weight - W_MIN) / (W_MAX - W_MIN) * (W - PAD.left - PAD.right);
const yFor = (row) => PAD.top + 30 + row * 78;

// Datos de entrenamiento incluidos en el libro: [pesoKg, clase]
const train = [
  [3, "gato"], [4, "gato"], [4, "gato"], [5, "gato"], [6, "gato"], [7, "gato"],
  [9, "gato"], [11, "perro"], [13, "perro"], [14, "perro"], [16, "perro"],
  [18, "perro"], [21, "perro"], [24, "perro"], [27, "perro"], [8, "perro"],
];
const test = [
  [5, "gato"], [10, "gato"], [12, "gato"], [15, "perro"], [19, "perro"], [25, "perro"],
];
const COLORS = { gato: "#1e6f5c", perro: "#b3541e" };

function predict(weight, threshold) {
  return weight >= threshold ? "perro" : "gato";
}
function accuracy(items, threshold) {
  const ok = items.filter(([w, cls]) => predict(w, threshold) === cls).length;
  return Math.round((ok / items.length) * 100);
}

function el(name, attrs, parent) {
  const node = document.createElementNS(SVGNS, name);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, String(v));
  parent.appendChild(node);
  return node;
}

let focused = null; // mascota nueva elegida al azar, si hay
function draw() {
  plot.replaceChildren();
  const threshold = Number(slider.value);
  sliderValue.textContent = String(threshold);

  el("line", { x1: PAD.left, y1: PAD.top, x2: W - PAD.right, y2: PAD.top, stroke: "#ddd3bf" }, plot);
  el("line", { x1: xFor(threshold), y1: PAD.top - 6, x2: xFor(threshold), y2: H - PAD.bottom, stroke: "#b3541e", "stroke-width": 3, "stroke-dasharray": "7 5" }, plot);
  const label = el("text", { x: xFor(threshold) + 8, y: PAD.top + 16, "font-size": 13, fill: "#b3541e", "font-family": "monospace" }, plot);
  label.textContent = "umbral " + threshold + " kg";

  const rows = { gato: 0, perro: 1 };
  for (const [weight, cls] of train) {
    el("circle", { cx: xFor(weight), cy: yFor(rows[cls]), r: 9, fill: COLORS[cls] }, plot);
  }
  for (const [i, [weight, cls]] of test.entries()) {
    const isFocused = focused !== null && focused.index === i;
    el("circle", {
      cx: xFor(weight), cy: yFor(rows[cls]) + 44, r: isFocused ? 13 : 10,
      fill: "none", stroke: COLORS[cls], "stroke-width": isFocused ? 4 : 2,
    }, plot);
    if (isFocused) {
      const t = el("text", { x: xFor(weight), y: yFor(rows[cls]) + 70, "text-anchor": "middle", "font-size": 13, fill: "#23201a", "font-family": "monospace" }, plot);
      t.textContent = "¿" + cls + "? → " + predict(weight, threshold);
    }
  }
  for (const [row, cls] of Object.entries(rows)) {
    const t = el("text", { x: PAD.left - 10, y: yFor(row) + 5, "text-anchor": "end", "font-size": 14, fill: COLORS[cls], "font-family": "Georgia, serif" }, plot);
    t.textContent = cls;
  }
  const axis = el("text", { x: W / 2, y: H - 12, "text-anchor": "middle", "font-size": 13, fill: "#6d675c", "font-family": "Georgia, serif" }, plot);
  axis.textContent = "peso (kg)";

  let text = "Con esta regla manual: acierta el " + accuracy(train, threshold) +
    " % de los ejemplos y el " + accuracy(test, threshold) + " % de las mascotas nuevas.";
  if (focused) {
    const [weight, cls] = test[focused.index];
    text += "\nMascota nueva de " + weight + " kg: tu regla dice «" + predict(weight, threshold) +
      "»; era un " + cls + ".";
  }
  resultado.textContent = text;
}

function bestThreshold() {
  let best = null;
  for (let candidate = W_MIN; candidate <= W_MAX; candidate++) {
    const score = train.filter(([w, cls]) => predict(w, candidate) === cls).length;
    if (best === null || score > best.score) best = { threshold: candidate, score };
  }
  return best.threshold;
}

slider.addEventListener("input", draw);
document.getElementById("entrenarBtn").addEventListener("click", () => {
  slider.value = String(bestThreshold());
  draw();
});
document.getElementById("nuevaMascotaBtn").addEventListener("click", () => {
  focused = { index: Math.floor(Math.random() * test.length) };
  draw();
});
draw();
