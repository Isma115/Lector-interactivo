// Ejercicio 4: continuación de texto por frecuencias (cadena de Markov
// diminuta). Cada fragmento ofrece opciones con su probabilidad; al elegir
// una, la historia se bifurca.

const STORY_START = "El zorro cruza el bosque";
const END = ". Y colorín colorado.";

// opciones: [texto que se añade, peso (veces que siguió en la historia), siguientes]
const TREE = [
  {
    texto: " al anochecer", peso: 5, siguientes: [
      {
        texto: ", y encuentra un río", peso: 5, siguientes: [
          {
            texto: " que brilla bajo la luna", peso: 4, siguientes: [
              { texto: " y bebe despacio", peso: 5, siguientes: null },
              { texto: " y ve su reflejo temblar", peso: 3, siguientes: null },
            ],
          },
          {
            texto: " que baja crecido tras la lluvia", peso: 3, siguientes: [
              { texto: " y busca un tronco para cruzarlo", peso: 4, siguientes: null },
              { texto: " y retrocede sin mojarse", peso: 3, siguientes: null },
            ],
          },
        ],
      },
      {
        texto: ", y escucha un búho", peso: 3, siguientes: [
          {
            texto: " que canta desde un pino", peso: 4, siguientes: [
              { texto: " y acelera el paso", peso: 4, siguientes: null },
              { texto: " y saluda con la cola", peso: 2, siguientes: null },
            ],
          },
          {
            texto: " que no deja de llamarle", peso: 2, siguientes: [
              { texto: " y trepa a mirar", peso: 3, siguientes: null },
              { texto: " y sigue su camino", peso: 3, siguientes: null },
            ],
          },
        ],
      },
    ],
  },
  {
    texto: " tras la tormenta", peso: 3, siguientes: [
      {
        texto: ", con las ramas mojadas", peso: 5, siguientes: [
          {
            texto: " y el sendero embarrado", peso: 4, siguientes: [
              { texto: " y salta de piedra en piedra", peso: 5, siguientes: null },
              { texto: " y deja huellas profundas", peso: 3, siguientes: null },
            ],
          },
          {
            texto: " y un olor a tierra nueva", peso: 3, siguientes: [
              { texto: " y sigue el rastro de un conejo", peso: 4, siguientes: null },
            ],
          },
        ],
      },
      {
        texto: ", todavía con truenos lejanos", peso: 2, siguientes: [
          {
            texto: " que hacen eco entre los árboles", peso: 4, siguientes: [
              { texto: " y se refugia bajo un roble", peso: 5, siguientes: null },
            ],
          },
        ],
      },
    ],
  },
  {
    texto: " sin hacer ruido", peso: 2, siguientes: [
      {
        texto: ", con las patas en silencio", peso: 5, siguientes: [
          {
            texto: " para no despertar al bosque", peso: 5, siguientes: [
              { texto: " y llega al claro al amanecer", peso: 5, siguientes: null },
              { texto: " y se tumba a esperar el sol", peso: 3, siguientes: null },
            ],
          },
        ],
      },
    ],
  },
];

const storyEl = document.getElementById("story");
const choicesEl = document.getElementById("choices");
const resultado = document.getElementById("resultado");
let story;
let currentOptions;

function restart() {
  story = STORY_START;
  currentOptions = TREE;
  render();
}

function render() {
  storyEl.textContent = story + (currentOptions ? " …" : END);
  choicesEl.replaceChildren();
  if (!currentOptions) {
    resultado.textContent = "Fin de esta versión. Reinicia y elige otro camino: la misma primera frase puede terminar de muchas maneras.";
    return;
  }
  const total = currentOptions.reduce((sum, option) => sum + option.peso, 0);
  resultado.textContent = "Elige la continuación más probable… o atrévete con la menos frecuente. En un modelo de lenguaje, este paso se repite miles de veces por respuesta.";
  for (const option of currentOptions) {
    const pct = Math.round((option.peso / total) * 100);
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = "«" + option.texto.trim() + "» · " + pct + " %";
    button.addEventListener("click", () => {
      story += option.texto;
      currentOptions = option.siguientes;
      render();
    });
    choicesEl.appendChild(button);
  }
}

document.getElementById("restartBtn").addEventListener("click", restart);
restart();
