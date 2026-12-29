// Ejercicio 3: (1) neurona única con plano de decisión; (2) red 2-3-1 con
// retropropagación real sobre XOR, avanzable por épocas.

const SVGNS = "http://www.w3.org/2000/svg";
function el(name, attrs, parent) {
  const node = document.createElementNS(SVGNS, name);
  for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, String(value));
  parent.appendChild(node);
  return node;
}
const sigmoid = (x) => 1 / (1 + Math.exp(-x));

// ---------- Prueba 1: neurona única ----------
const heatmap = document.getElementById("heatmap");
const neuronInputs = ["w1", "w2", "sesgo", "x1", "x2"].map((id) => document.getElementById(id));
const [w1El, w2El, sesgoEl, x1El, x2El] = neuronInputs;
const neuronOut = document.getElementById("salidaNeurona");

function neuronValue(x1, x2) {
  return sigmoid(Number(w1El.value) * x1 + Number(w2El.value) * x2 + Number(sesgoEl.value));
}
function mixColor(t) {
  const from = [52, 96, 140]; // azul (0)
  const to = [255, 184, 0]; // ámbar (1)
  const rgb = from.map((c, i) => Math.round(c + (to[i] - c) * t));
  return `rgb(${rgb[0]},${rgb[1]},${rgb[2]})`;
}
function drawNeuron() {
  for (const input of neuronInputs) {
    document.getElementById(input.id + "Valor").textContent = Number(input.value).toFixed(1);
  }
  const cols = 28, rows = 15, cw = 560 / cols, ch = 300 / rows;
  heatmap.replaceChildren();
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const x1 = (c + 0.5) / cols;
      const x2 = 1 - (r + 0.5) / rows;
      el("rect", { x: c * cw, y: r * ch, width: cw + 0.5, height: ch + 0.5, fill: mixColor(neuronValue(x1, x2)) }, heatmap);
    }
  }
  const px = Number(x1El.value) * 560;
  const py = (1 - Number(x2El.value)) * 300;
  el("circle", { cx: px, cy: py, r: 9, fill: "#fffdf7", stroke: "#23201a", "stroke-width": 3 }, heatmap);
  const out = neuronValue(Number(x1El.value), Number(x2El.value));
  neuronOut.textContent =
    "Para x₁=" + Number(x1El.value).toFixed(2) + " y x₂=" + Number(x2El.value).toFixed(2) +
    ", la neurona responde " + out.toFixed(2) + " → decisión: " + (out >= 0.5 ? "SÍ (ámbar)" : "NO (azul)") +
    ".\nLa frontera entre colores es la recta w₁x₁ + w₂x₂ + b = 0.";
}
for (const input of neuronInputs) input.addEventListener("input", drawNeuron);
drawNeuron();

// ---------- Prueba 2: red 2-3-1 entrenando XOR ----------
const INITIAL = {
  W1: [[1.5, -1.2, 0.8], [-0.9, 1.4, -1.6]],
  B1: [-0.3, 0.2, 0.5],
  W2: [1.2, -1.4, 0.9],
  B2: -0.4,
};
const XOR = [[[0, 0], 0], [[0, 1], 1], [[1, 0], 1], [[1, 1], 0]];
let W1, B1, W2, B2, epochs, errorHistory;

function resetNetwork() {
  W1 = INITIAL.W1.map((row) => [...row]);
  B1 = [...INITIAL.B1];
  W2 = [...INITIAL.W2];
  B2 = INITIAL.B2;
  epochs = 0;
  errorHistory = [currentError()];
}
function forward(x) {
  const h = [0, 1, 2].map((j) => sigmoid(W1[0][j] * x[0] + W1[1][j] * x[1] + B1[j]));
  return { h, o: sigmoid(W2[0] * h[0] + W2[1] * h[1] + W2[2] * h[2] + B2) };
}
function currentError() {
  return XOR.reduce((sum, [x, y]) => sum + (forward(x).o - y) ** 2, 0) / XOR.length;
}
function trainEpochs(count) {
  const lr = 0.8;
  for (let e = 0; e < count; e++) {
    const gW1 = [[0, 0, 0], [0, 0, 0]], gB1 = [0, 0, 0], gW2 = [0, 0, 0];
    let gB2 = 0;
    for (const [x, y] of XOR) {
      const { h, o } = forward(x);
      const dO = (o - y) * o * (1 - o);
      for (let j = 0; j < 3; j++) {
        gW2[j] += dO * h[j];
        const dH = dO * W2[j] * h[j] * (1 - h[j]);
        gW1[0][j] += dH * x[0];
        gW1[1][j] += dH * x[1];
        gB1[j] += dH;
      }
      gB2 += dO;
    }
    const n = XOR.length;
    for (let j = 0; j < 3; j++) { W2[j] -= (lr * gW2[j]) / n; B1[j] -= (lr * gB1[j]) / n; }
    B2 -= (lr * gB2) / n;
    for (let i = 0; i < 2; i++) for (let j = 0; j < 3; j++) W1[i][j] -= (lr * gW1[i][j]) / n;
  }
  epochs += count;
  errorHistory.push(currentError());
}

const redSvg = document.getElementById("redSvg");
const errorSvg = document.getElementById("errorSvg");
const redOut = document.getElementById("salidaRed");
const IN_POS = [[70, 80], [70, 220]];
const HID_POS = [[280, 55], [280, 150], [280, 245]];
const OUT_POS = [490, 150];

function drawNetwork() {
  redSvg.replaceChildren();
  const edge = (x1, y1, x2, y2, w) => {
    el("line", {
      x1, y1, x2, y2,
      stroke: w >= 0 ? "#b3541e" : "#34608c",
      "stroke-width": 1 + Math.min(6, Math.abs(w) * 2.5),
      opacity: 0.35 + Math.min(0.65, Math.abs(w) * 0.3),
    }, redSvg);
  };
  for (let i = 0; i < 2; i++) for (let j = 0; j < 3; j++) edge(IN_POS[i][0], IN_POS[i][1], HID_POS[j][0], HID_POS[j][1], W1[i][j]);
  for (let j = 0; j < 3; j++) edge(HID_POS[j][0], HID_POS[j][1], OUT_POS[0], OUT_POS[1], W2[j]);

  const nodeData = [
    ...IN_POS.map((p, i) => ({ ...Object.fromEntries(["x", "y"].map((k, idx) => [k, p[idx]])), label: "x" + (i + 1) })),
    ...HID_POS.map((p) => ({ x: p[0], y: p[1], label: "h" })),
    { x: OUT_POS[0], y: OUT_POS[1], label: "salida" },
  ];
  for (const n of nodeData) {
    el("circle", { cx: n.x, cy: n.y, r: 24, fill: "#fffdf7", stroke: "#23201a", "stroke-width": 2 }, redSvg);
    const t = el("text", { x: n.x, y: n.y + 5, "text-anchor": "middle", "font-size": 14, fill: "#23201a", "font-family": "Georgia, serif" }, redSvg);
    t.textContent = n.label;
  }

  errorSvg.replaceChildren();
  const PW = 560, PH = 180, PADL = 44, PADB = 26;
  const maxErr = 0.3;
  el("line", { x1: PADL, y1: 10, x2: PADL, y2: PH - PADB, stroke: "#ddd3bf" }, errorSvg);
  el("line", { x1: PADL, y1: PH - PADB, x2: PW - 12, y2: PH - PADB, stroke: "#ddd3bf" }, errorSvg);
  const yAxis = el("text", { x: 8, y: 22, "font-size": 12, fill: "#6d675c", "font-family": "monospace" }, errorSvg);
  yAxis.textContent = "error";
  if (errorHistory.length > 1) {
    const points = errorHistory.map((err, i) => {
      const x = PADL + (i / Math.max(1, errorHistory.length - 1)) * (PW - PADL - 70);
      const y = 10 + (1 - Math.min(err, maxErr) / maxErr) * (PH - PADB - 16);
      return `${x},${y}`;
    }).join(" ");
    el("polyline", { points, fill: "none", stroke: "#b3541e", "stroke-width": 3 }, errorSvg);
  }
  const caption = el("text", { x: PADL, y: PH - 8, "font-size": 12, fill: "#6d675c", "font-family": "monospace" }, errorSvg);
  caption.textContent = "épocas de entrenamiento →";

  const lines = XOR.map(([x, y]) => {
    const o = forward(x).o;
    return `[${x[0]},${x[1]}] → ${o.toFixed(2)} (objetivo ${y}) ${Math.abs(o - y) < 0.25 ? "✓" : "…"}`;
  });
  redOut.textContent =
    "Épocas: " + epochs + " · Error medio: " + currentError().toFixed(3) +
    "\n" + lines.join("\n");
}

document.getElementById("pasoBtn").addEventListener("click", () => {
  trainEpochs(100);
  drawNetwork();
});
document.getElementById("reiniciarBtn").addEventListener("click", () => {
  resetNetwork();
  drawNetwork();
});
resetNetwork();
drawNetwork();
