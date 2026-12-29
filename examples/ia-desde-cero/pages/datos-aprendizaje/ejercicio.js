// Ejercicio 2: k-NN que memoriza (k=1) frente a generalizar (k mayor),
// con datos reservados y etiquetas erróneas en el entrenamiento.

const SVGNS = "http://www.w3.org/2000/svg";
const plot = document.getElementById("plot");
const kSlider = document.getElementById("kSlider");
const kValor = document.getElementById("kValor");
const resultado = document.getElementById("resultado");
const W = 560, H = 340, PAD = 28;
const xFor = (x) => PAD + (x / 100) * (W - 2 * PAD);
const yFor = (y) => H - PAD - (y / 100) * (H - 2 * PAD);

// Generador pseudoaleatorio con semilla: el mismo conjunto en cada visita.
function mulberry32(seed) {
  return function () {
    seed |= 0; seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const rand = mulberry32(20261223);
function cluster(cx, cy, spread) {
  const angle = rand() * Math.PI * 2;
  const radius = Math.abs(rand() + rand() - 1) * spread;
  return [cx + Math.cos(angle) * radius, cy + Math.sin(angle) * radius];
}

const train = [];
for (let i = 0; i < 13; i++) train.push({ x: cluster(30, 32, 26), y: "A" });
for (let i = 0; i < 13; i++) train.push({ x: cluster(70, 68, 26), y: "B" });
// Errores de etiquetado incluidos a propósito en los datos de entrenamiento.
train.push({ x: [72, 66], y: "A" }, { x: [28, 34], y: "B" }, { x: [66, 74], y: "A" }, { x: [34, 28], y: "B" });
const test = [];
for (let i = 0; i < 6; i++) test.push({ x: cluster(30, 32, 26), y: "A" });
for (let i = 0; i < 6; i++) test.push({ x: cluster(70, 68, 26), y: "B" });

const COLORS = { A: "#1e6f5c", B: "#b3541e" };

function currentK() {
  return document.getElementById("modoMemorizar").checked ? 1 : Number(kSlider.value);
}
function predict(point, k) {
  const sorted = [...train].sort((a, b) => dist2(point, a.x) - dist2(point, b.x));
  const votes = { A: 0, B: 0 };
  for (const p of sorted.slice(0, k)) votes[p.y] += 1;
  return votes.A >= votes.B ? "A" : "B";
}
function dist2(p, q) {
  return (p[0] - q[0]) ** 2 + (p[1] - q[1]) ** 2;
}
function accuracy(items, k) {
  const ok = items.filter((p) => predict(p.x, k) === p.y).length;
  return Math.round((ok / items.length) * 100);
}
function el(name, attrs, parent) {
  const node = document.createElementNS(SVGNS, name);
  for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, String(value));
  parent.appendChild(node);
  return node;
}

let tested = false;
let testPredictions = new Map();
function draw() {
  plot.replaceChildren();
  kSlider.disabled = document.getElementById("modoMemorizar").checked;
  kValor.textContent = String(currentK());
  for (const p of train) {
    el("circle", { cx: xFor(p.x[0]), cy: yFor(p.x[1]), r: 8, fill: COLORS[p.y] }, plot);
  }
  test.forEach((p, i) => {
    const predicted = testPredictions.get(i);
    el("circle", {
      cx: xFor(p.x[0]), cy: yFor(p.x[1]), r: 11, fill: "none",
      stroke: predicted ? COLORS[predicted] : "#6d675c", "stroke-width": predicted ? 4 : 2,
    }, plot);
    if (predicted) {
      const t = el("text", { x: xFor(p.x[0]), y: yFor(p.x[1]) - 16, "text-anchor": "middle", "font-size": 12, fill: COLORS[predicted], "font-family": "monospace" }, plot);
      t.textContent = predicted === p.y ? "✓" : "✗";
    }
  });
  const legend = el("text", { x: PAD, y: 20, "font-size": 13, fill: "#6d675c", "font-family": "Georgia, serif" }, plot);
  legend.textContent = tested ? "Huecos: datos reservados ya probados" : "Huecos: datos reservados (aún sin usar)";
}

document.querySelectorAll('input[name="modo"]').forEach((radio) => radio.addEventListener("change", draw));
kSlider.addEventListener("input", draw);
document.getElementById("probarBtn").addEventListener("click", () => {
  const k = currentK();
  tested = true;
  testPredictions = new Map(test.map((p, i) => [i, predict(p.x, k)]));
  draw();
  const trainAcc = accuracy(train, k);
  const testAcc = accuracy(test, k);
  let text = "Modo " + (k === 1 ? "memorizar (k=1)" : "generalizar (k=" + k + ")") +
    ":\n· Precisión en los datos de entrenamiento: " + trainAcc + " %" +
    "\n· Precisión en los datos reservados: " + testAcc + " %";
  if (k === 1 && testAcc < trainAcc) {
    text += "\nEso es sobreajuste: se aprendió hasta los errores de etiquetado. Perfecto en sus apuntes, peor en el examen.";
  } else if (testAcc >= 90) {
    text += "\nCon k mayor el modelo se fija en la tendencia y acierta también lo nuevo.";
  }
  resultado.textContent = text;
});
draw();
