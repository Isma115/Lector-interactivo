const toolbar = document.getElementById("toolbar");
const indexBtn = document.getElementById("indexBtn");
const indexPanel = document.getElementById("indexPanel");
const indexList = document.getElementById("indexList");
const bookTitle = document.getElementById("bookTitle");
const pagePosition = document.getElementById("pagePosition");
const loadingText = document.getElementById("loadingText");
const prevBtn = document.getElementById("prevBtn");
const nextBtn = document.getElementById("nextBtn");
const warningBox = document.getElementById("warningBox");
const warningText = document.getElementById("warningText");
const errorBox = document.getElementById("errorBox");
const errorText = document.getElementById("errorText");
const retryBtn = document.getElementById("retryBtn");
const startPanel = document.getElementById("startPanel");
const editorControls = document.getElementById("editorControls");
const editorBackBtn = document.getElementById("editorBackBtn");
const editorWelcome = document.getElementById("editorWelcome");
const editorProject = document.getElementById("editorProject");
const editorProjectName = document.getElementById("editorProjectName");
const editorNewBtn = document.getElementById("editorNewBtn");
const editorOpenFolderBtn = document.getElementById("editorOpenFolderBtn");
const editorCreateForm = document.getElementById("editorCreateForm");
const editorTitle = document.getElementById("editorTitle");
const editorCreateBtn = document.getElementById("editorCreateBtn");
const editorRefreshBtn = document.getElementById("editorRefreshBtn");
const editorExportBtn = document.getElementById("editorExportBtn");
const editorStatus = document.getElementById("editorStatus");
const editorProgress = document.getElementById("editorProgress");
const editorIssue = document.getElementById("editorIssue");
const editorConversationToggle = document.getElementById("editorConversationToggle");
const editorConversation = document.getElementById("editorConversation");
const editorProvider = document.getElementById("editorProvider");
const editorModel = document.getElementById("editorModel");
const editorEffort = document.getElementById("editorEffort");
const effortChoices = new Map();
const editorCustomRow = document.getElementById("editorCustomRow");
const editorCustomModel = document.getElementById("editorCustomModel");
const editorDetectBtn = document.getElementById("editorDetectBtn");
const editorProviderIssue = document.getElementById("editorProviderIssue");
const editorTranscript = document.getElementById("editorTranscript");
const editorPermission = document.getElementById("editorPermission");
const editorPermissionTitle = document.getElementById("editorPermissionTitle");
const editorPermissionDescription = document.getElementById("editorPermissionDescription");
const editorPermissionOptions = document.getElementById("editorPermissionOptions");
const editorSendForm = document.getElementById("editorSendForm");
const editorPrompt = document.getElementById("editorPrompt");
const generationStatus = document.getElementById("generationStatus");
const liveCode = document.getElementById("liveCode");
const promptLabel = document.getElementById("promptLabel");
const dismissEdit = document.getElementById("dismissEdit");
const editHint = document.getElementById("editHint");
let chatDraft = "";
let editInstruction = "";
let editTarget;
let generatingSection = false;
let generationSlotHeight = 0;
const inline = document.getElementById("inline");
const editFormObserver = new ResizeObserver(measureEditForm);
function measureEditForm() {
    if (editTarget && !generatingSection) sendSlot(editTarget, Math.ceil(editorSendForm.getBoundingClientRect().height));
}
function measureGenerationSlot() {
    if (!generatingSection || !editTarget) return;
    const height = Math.ceil(inline.getBoundingClientRect().height);
    if (height) generationSlotHeight = height;
    if (generationSlotHeight) sendSlot(editTarget, generationSlotHeight);
}
function restoreGenerationStatus() {
    generatingSection = false;
    generationSlotHeight = 0;
    liveCode.hidden = true;
    liveCode.textContent = "";
    if (generationStatus.parentElement !== editorProgress) editorProgress.prepend(generationStatus);
}
function setEditTarget(target, forGeneration) {
    const previous = editTarget;
    if (!target) {
        if (!previous) return;
        if (!forGeneration) {
            editTarget = undefined;
            restoreGenerationStatus();
            sendSlot(previous, 0);
            inline.hidden = true;
        }
        dismissEdit.hidden = editHint.hidden = true;
        editFormObserver?.disconnect();
        editInstruction = editorPrompt.placeholder = "";
        promptLabel.textContent = "Petición";
        editorPrompt.value = chatDraft;
        chatDraft = "";
        editorConversation.append(editorSendForm);
        if (forGeneration) inline.append(generationStatus);
        updateSend();
        return;
    }
    if (previous) sendSlot(previous, 0);
    if (generatingSection) restoreGenerationStatus();
    inline.hidden = false;
    inline.style.top = "-300px";
    editTarget = target;
    dismissEdit.hidden = false;
    if (!previous) {
        chatDraft = editorPrompt.value;
    }
    if (previous?.path !== target.path || previous.section !== target.section) {
        editorPrompt.value = "";
    }
    const { action, path, section } = target;
    const modify = action === "regenerate";
    const [start, end] = section.split("-");
    const whole = section === "0";
    const selector = "body" + start.split(".").map((n)=>` > :nth-child(${n})`).join("");
    const content = whole ? "el contenido principal (<main> o, si no existe, <body>)" : `el bloque que empieza en ${selector} y termina en el hijo ${end} del mismo padre, ambos incluidos (DOM sin controles del editor)`;
    const position = whole ? "al final del contenido principal" : `inmediatamente después de ${content}`;
    promptLabel.textContent = `${modify ? "Modificar con IA" : "Añadir contenido con IA"} · ${path}`;
    editorPrompt.placeholder = modify ? "Describe qué quieres cambiar" : "Describe el contenido que quieres añadir";
    editInstruction = modify ? `En ${path}, regenera únicamente ${content} en su ubicación actual. Conserva su ID, los enlaces y el resto del documento. No dupliques el bloque.` : `En ${path}, inserta una nueva <section> ${position}. Conserva el contenido existente.`;
    inline.append(editorSendForm);
    editFormObserver.observe(editorSendForm);
    updateSend();
    measureEditForm();
}
dismissEdit.addEventListener("click", ()=>{
    if (generatingSection) return;
    setEditTarget();
    (editorConversation.hidden ? editorConversationToggle : editorPrompt).focus();
});
editorSendForm.addEventListener("keydown", (event)=>{
    if (event.key === "Escape" && editTarget && !generatingSection) dismissEdit.click();
});
editorSendForm.addEventListener("wheel", (event)=>{
    if (!editTarget || generatingSection || event.ctrlKey || !event.deltaY || event.target === editorPrompt && editorPrompt.scrollHeight > editorPrompt.clientHeight || editorSendForm.scrollHeight > editorSendForm.clientHeight) return;
    event.preventDefault();
    document.getElementById("bookScroll").dispatchEvent(new WheelEvent("wheel", {
        deltaY: event.deltaY,
        deltaMode: event.deltaMode
    }));
}, {
    passive: false
});
const editorSendBtn = document.getElementById("editorSendBtn");
const editorCancelBtn = document.getElementById("editorCancelBtn");
const openBtn = document.getElementById("openBtn");
const closeBtn = document.getElementById("closeBtn");
let state;
let editorState = {
    phase: "closed",
    projectName: null,
    providers: [],
    runId: null,
    preview: "none"
};
let indexOpen = false;
let indexedBook = null;
let submission = null;
let permission = null;
let activity = "";
let detection = "";
let selectedAgent = "codex";
let providerChanged = false;
const customOption = "#manual";
const providerLabels = {
    codex: "Codex",
    claude: "Claude Code",
    opencode: "OpenCode",
    pi: "Pi",
    hermes: "Hermes Agent"
};
const modelChoices = new Map();
const threads = new Map();
let currentEntry = null;
let visibleAnswer = null;
let visibleResult = null;
let visibleThread = "";
const encoder = new TextEncoder();
function editorActive() {
    return editorState.phase !== "closed";
}
function syncStartPanel() {

    startPanel.hidden = state.book !== null || state.status === "opening" || editorActive();
}
function showConversation(open) {
    editorConversation.hidden = !open;
    editorConversationToggle.setAttribute("aria-expanded", String(open));
    if (open) editorTranscript.scrollTop = editorTranscript.scrollHeight;
}
function renderEditor(next) {

    const previous = editorState;
    editorState = next;
    if (next.phase === "stopping" && previous.phase !== "stopping") activity = "";
    const active = editorActive();
    if (!active && previous.phase !== "closed") {
        threads.clear();
        modelChoices.clear();
        selectedAgent = "codex";
        providerChanged = false;
        detection = "";
        activity = "";
        currentEntry = null;
        visibleThread = "";
        submission = null;
        showConversation(false);
        setEditTarget();
        editorPrompt.value = "";
        renderThread();
    }
    if (generatingSection && next.phase !== "running" && next.phase !== "permission") setEditTarget();
    if (next.runId && next.turn && currentEntry?.runId !== next.runId) {
        const key = threadKey(next.turn.provider, next.turn.model);
        const draft = submission?.provider === next.turn.provider && submission.model === next.turn.model ? submission : null;
        const entry = {
            user: draft?.prompt ?? "",
            assistant: "",
            result: ""
        };
        const entries = threads.get(key) ?? [];
        entries.push(entry);
        threads.set(key, entries);
        currentEntry = {
            runId: next.runId,
            key,
            entry
        };
        activity = "";
        if (draft) {
            submission = null;
            editorPrompt.value = "";
            if (editTarget) {
                generatingSection = true;
                setEditTarget(undefined, true);
            } else setEditTarget();
        }
    }
    if (permission && (next.phase !== "permission" || next.runId !== permission.runId)) clearPermission();
    openBtn.disabled = closeBtn.disabled = active;
    const hasProject = next.projectName !== null;
    editorControls.hidden = !active;
    editorWelcome.hidden = hasProject;
    editorProject.hidden = !hasProject;
    editorProjectName.textContent = next.copyPath ? `${next.projectName} · Copia editable en ${next.copyPath}` : next.projectName ?? "";
    editorProjectName.title = editorProjectName.textContent;
    const working = next.phase !== "welcome" && next.phase !== "idle";
    editorNewBtn.disabled = editorOpenFolderBtn.disabled = editorTitle.disabled = editorCreateBtn.disabled = working;
    editorRefreshBtn.disabled = working;
    editorExportBtn.disabled = working || next.preview !== "current";
    editorBackBtn.disabled = active && working && next.phase !== "running" && next.phase !== "permission";
    editorDetectBtn.disabled = working || !!next.detecting;
    editorPrompt.disabled = working;
    generationStatus.hidden = next.phase !== "running";
    if (generatingSection) measureGenerationSlot();
    editorCancelBtn.hidden = !next.runId;
    editorCancelBtn.disabled = next.phase === "stopping";
    if (!active || hasProject) {
        editorCreateForm.hidden = true;
        editorNewBtn.setAttribute("aria-expanded", "false");
        editorTitle.value = "";
    }
    const status = {
        opening: state?.book ? "Preparando la edición del libro…" : "Abriendo carpeta…",
        confirming: "Esperando confirmación de la carpeta…",
        permission: "El agente espera una respuesta",
        refreshing: "Actualizando vista previa…",
        exporting: "Exportando libro…",
        stopping: next.runId ? "Esperando el cierre del agente…" : "Cerrando editor…"
    };
    setEditorStatus(next.runId && activity && (next.phase === "running" || next.phase === "stopping") ? activity : status[next.phase] ?? (next.detecting ? "Detectando CLI…" : next.preview === "stale" ? "Vista previa desactualizada" : ""));
    showEditorIssue(next.issue ?? "");
    if (hasProject) {
        const signature = JSON.stringify(next.providers);
        if (signature !== detection) {
            detection = signature;
            if (!providerChanged && !next.providers.some((agent)=>agent.id === selectedAgent && agent.available)) {
                selectedAgent = next.providers.find((agent)=>agent.available)?.id ?? selectedAgent;
            }
            renderProviderChoices();
        } else updateSend();
        if (currentEntry?.runId === next.runId && previous.runId !== next.runId) renderThread();
    }
    syncStartPanel();
    if (!active && previous.phase !== "closed") {
        (state?.book ? indexBtn : document.getElementById("startOpenBtn"))?.focus();
    } else if (active && previous.phase === "closed") {
        (hasProject ? editorConversationToggle : editorNewBtn).focus();
    } else if (next.phase === "idle" && previous.phase === "refreshing" && (document.activeElement === document.body || document.activeElement === editorCancelBtn)) {
        (editorConversation.hidden ? editorConversationToggle : editorPrompt).focus();
    }
    if (hasProject && !previous.projectName && !next.providers.length && next.phase === "idle") {
        send("detect");
    }
}
function currentIndex() {
    if (!state.book) return -1;
    const activeId = state.currentPageId ?? state.targetPageId;
    return state.book.pages.findIndex((page)=>page.id === activeId);
}
function buildIndex() {
    indexList.replaceChildren();
    indexedBook = state.book;
    if (!state.book) return;
    for (const page of state.book.pages){
        const item = document.createElement("li");
        const button = document.createElement("button");
        button.type = "button";
        button.className = "index-item";
        button.dataset.pageId = page.id;
        button.textContent = page.title;
        button.addEventListener("click", ()=>{
            setIndexOpen(false);
            send("goTo", page.id);
        });
        item.appendChild(button);
        indexList.appendChild(item);
    }
}
function refreshIndexMarks() {
    for (const element of indexList.querySelectorAll(".index-item")){
        const pageId = element.dataset.pageId;
        const isCurrent = pageId === state.currentPageId;
        element.classList.toggle("is-current", isCurrent);
        element.classList.toggle("is-target", !isCurrent && pageId === state.targetPageId);
        if (isCurrent) element.setAttribute("aria-current", "page");
        else element.removeAttribute("aria-current");
    }
}
function setIndexOpen(open) {
    indexOpen = open;
    indexPanel.hidden = !open;
    indexBtn.setAttribute("aria-expanded", String(open));
    indexBtn.setAttribute("aria-label", open ? "Ocultar índice" : "Mostrar índice");
    indexBtn.title = open ? "Ocultar índice" : "Mostrar índice";
}
function render(next) {
    state = next;
    if (next.status !== "ready") setEditTarget();
    const hasBook = state.book !== null;
    if (!hasBook && indexOpen) setIndexOpen(false);
    if (state.book?.id !== indexedBook?.id || state.book?.pages.length !== indexedBook?.pages.length || state.book?.pages.some((page, index)=>page.id !== indexedBook?.pages[index]?.id || page.title !== indexedBook?.pages[index]?.title)) buildIndex();
    toolbar.hidden = !hasBook;
    document.getElementById("bookScroll").hidden = !hasBook;
    syncStartPanel();
    loadingText.hidden = state.status !== "loading" && state.status !== "opening";
    bookTitle.textContent = state.book?.title ?? "";
    const idx = currentIndex();
    pagePosition.textContent = state.book && idx >= 0 ? `${idx + 1} / ${state.book.pages.length}` : "";
    pagePosition.setAttribute("aria-label", state.book && idx >= 0 ? `Página ${idx + 1} de ${state.book.pages.length}` : "Página actual");
    const baseIndex = idx;
    prevBtn.disabled = !hasBook || baseIndex <= 0;
    nextBtn.disabled = !hasBook || baseIndex < 0 || baseIndex >= (state.book?.pages.length ?? 0) - 1;
    if (state.warning) {
        warningText.textContent = state.warning.message;
        warningBox.hidden = false;
    } else {
        warningBox.hidden = true;
    }
    if (state.error) {
        errorText.textContent = state.error.message;
        errorBox.hidden = false;
        retryBtn.hidden = !(state.status === "error" && state.targetPageId !== null);
    } else {
        errorBox.hidden = true;
    }
    refreshIndexMarks();
}
function reportFailure(error) {
    errorText.textContent = error instanceof Error ? error.message : String(error);
    retryBtn.hidden = true;
    errorBox.hidden = false;
}
document.getElementById("startOpenBtn").addEventListener("click", ()=>{
    send("openBook");
});
openBtn.addEventListener("click", ()=>{
    send("openBook");
});
closeBtn.addEventListener("click", ()=>{
    send("closeBook");
});
indexBtn.addEventListener("click", ()=>{
    setIndexOpen(!indexOpen);
    if (indexOpen) {
        indexList.querySelector(".is-current")?.focus();
    }
});
prevBtn.addEventListener("click", ()=>{
    const idx = currentIndex();
    if (idx > 0 && state.book) send("goTo", state.book.pages[idx - 1].id);
});
nextBtn.addEventListener("click", ()=>{
    const idx = currentIndex();
    if (idx >= 0 && state.book && idx < state.book.pages.length - 1) {
        send("goTo", state.book.pages[idx + 1].id);
    }
});
retryBtn.addEventListener("click", ()=>{
    if (state.targetPageId) send("goTo", state.targetPageId);
});
function showEditorIssue(message) {
    editorIssue.textContent = message;
    editorIssue.hidden = !message;
}
function setEditorStatus(message) {
    if (editorStatus.textContent === message) return;
    editorStatus.hidden = !message;
    editorStatus.textContent = message;
}
function providerInfo() {
    return editorState.providers.find(({ id })=>id === selectedAgent);
}
function selectedModel() {
    if (editorModel.value === customOption) return editorCustomModel.value.trim() || null;
    return editorModel.value || null;
}
function threadKey(provider, model) {
    return JSON.stringify([
        provider,
        model
    ]);
}
function updateSend() {
    if (editInstruction) {
        dismissEdit.disabled = !!submission;
        editHint.textContent = editorState.detecting ? "Detectando agentes…" : !providerInfo()?.available ? "Selecciona un agente disponible." : editorModel.value === customOption && !selectedModel() ? "Escribe el nombre del modelo." : "";
        editHint.hidden = !editHint.textContent;
    }
    editorSendBtn.disabled = editorState.phase !== "idle" || !!submission || !providerInfo()?.available || editorModel.value === customOption && !selectedModel() || !editorPrompt.value.trim();
}
function renderEfforts() {
    const model = selectedModel();
    const levels = editorModel.value === customOption && !model ? [] : (providerInfo()?.efforts?.[model ?? ""] ?? providerInfo()?.efforts?.["*"] ?? []);
    const labels = new Map(Object.entries({
        off: "Desactivado",
        none: "Ninguno",
        minimal: "Mínimo",
        low: "Bajo",
        medium: "Medio",
        high: "Alto",
        xhigh: "Muy alto",
        max: "Máximo"
    }));
    editorEffort.replaceChildren(new Option("Predeterminado", ""), ...levels.map((level)=>new Option(labels.get(level) ?? level, level)));
    const saved = effortChoices.get(threadKey(selectedAgent, model));
    if (saved && levels.includes(saved)) editorEffort.value = saved;
    editorEffort.disabled = !levels.length;
    editorEffort.title = levels.length ? "" : "El agente no anuncia niveles para este modelo";
}
function renderModels() {
    const provider = providerInfo();
    const saved = modelChoices.get(selectedAgent);
    const values = [
        ...new Set(provider?.models ?? [])
    ];
    editorModel.replaceChildren(new Option("Predeterminado", ""), ...values.map((model)=>new Option(model, model)), ...provider?.customModel ? [
        new Option("Otro modelo…", customOption)
    ] : []);
    if ([
        ...editorModel.options
    ].some(({ value })=>value === saved?.choice)) {
        editorModel.value = saved.choice;
    }
    editorCustomModel.value = saved?.custom ?? "";
    editorCustomRow.hidden = editorModel.value !== customOption;
    editorModel.disabled = !provider?.available;
    editorProviderIssue.textContent = provider?.reason ?? "";
    editorProviderIssue.hidden = !editorProviderIssue.textContent;
    renderEfforts();
    renderThread();
    updateSend();
}
function renderProviderChoices() {
    editorProvider.replaceChildren(...Object.keys(providerLabels).map((id)=>{
        const info = editorState.providers.find((entry)=>entry.id === id);
        const suffix = info?.available ? info.version ? " · " + info.version : "" : info ? " · No disponible" : "";
        return new Option(providerLabels[id] + suffix, id);
    }));
    editorProvider.value = selectedAgent;
    renderModels();
}
function renderThread() {
    visibleThread = threadKey(selectedAgent, selectedModel());
    visibleAnswer = null;
    visibleResult = null;
    editorTranscript.replaceChildren();
    const fragment = document.createDocumentFragment();
    for (const entry of threads.get(visibleThread) ?? []){
        const turn = document.createElement("article");
        const user = document.createElement("p");
        const assistant = document.createElement("p");
        const result = document.createElement("p");
        user.className = "editor-message";
        assistant.className = "editor-message";
        result.className = "editor-turn-result";
        const userLabel = document.createElement("strong");
        userLabel.textContent = "Tú";
        const agentLabel = document.createElement("strong");
        agentLabel.textContent = providerLabels[selectedAgent];
        user.append(userLabel, document.createTextNode(entry.user));
        const answer = document.createTextNode(entry.assistant);
        assistant.append(agentLabel, answer);
        result.textContent = entry.result;
        result.hidden = !entry.result;
        turn.append(user, assistant, result);
        fragment.append(turn);
        if (entry === currentEntry?.entry) {
            visibleAnswer = answer;
            visibleResult = result;
        }
    }
    editorTranscript.append(fragment);
    editorTranscript.scrollTop = editorTranscript.scrollHeight;
}
function clearPermission() {
    permission = null;
    const hadFocus = editorPermission.contains(document.activeElement);
    editorPermission.hidden = true;
    editorPermissionOptions.replaceChildren();
    if (hadFocus && !editorCancelBtn.disabled) editorCancelBtn.focus();
}
function showPermission(event) {
    permission = event;
    editorPermissionDescription.textContent = event.description;
    editorPermissionOptions.replaceChildren(...event.options.map(({ id, label })=>{
        const button = document.createElement("button");
        button.className = "editor-btn";
        button.type = "button";
        button.textContent = label;
        button.addEventListener("click", ()=>{
            if (permission !== event) return;
            send("respond", {
                runId: event.runId,
                requestId: event.requestId,
                optionId: id
            });
        });
        return button;
    }));
    editorPermission.hidden = false;
    editorPermissionTitle.focus();
}
function handleLivePreview(live) {
    if (!generatingSection || !editTarget || live.runId !== editorState.runId || live.path !== editTarget.path) return;
    const follow = liveCode.scrollHeight - liveCode.scrollTop - liveCode.clientHeight < 32;
    liveCode.textContent = live.code;
    liveCode.hidden = false;
    if (follow) liveCode.scrollTop = liveCode.scrollHeight;
    const frame = editTarget.frame;
    frame.measured = undefined;
    frame.loadFailed = false;
    if (frame.indicator) frame.indicator.hidden = false;
    frame.contentWindow?.location.replace(frame.src);
    measureGenerationSlot();
}
function handleEditorEvent(event) {
    if (event.type === "edit") {
        if (submission || editorState.phase !== "idle") return;
        if (indexOpen) setIndexOpen(false);
        showConversation(false);
        setEditTarget(event);
        editorPrompt.disabled = false;
        editorPrompt.focus();
        return;
    }
    if (event.type === "edit-dismiss") {
        if (editTarget?.id === event.id) setEditTarget();
        return;
    }
    if (event.type === "state") {
        renderEditor(event.state);
        return;
    }
    if (currentEntry?.runId !== event.runId) return;
    const { entry, key } = currentEntry;
    if (event.type === "delta") {
        entry.assistant += event.text;
        if (key === visibleThread && visibleAnswer) {
            const follow = editorTranscript.scrollHeight - editorTranscript.scrollTop - editorTranscript.clientHeight < 32;
            visibleAnswer.appendData(event.text);
            if (follow) editorTranscript.scrollTop = editorTranscript.scrollHeight;
        }
    } else if (event.type === "activity") {
        activity = event.label;
        setEditorStatus(activity);
    } else if (event.type === "permission") {
        showPermission(event);
    } else {
        clearPermission();
        entry.result = event.status === "done" ? "Turno completado" : event.status === "cancelled" ? "Turno cancelado" : event.message ?? "El turno falló";
        setEditorStatus(entry.result);
        if (visibleResult && key === visibleThread) {
            visibleResult.textContent = entry.result;
            visibleResult.hidden = false;
        }
        activity = "";
        currentEntry = null;
    }
}
editorNewBtn.addEventListener("click", ()=>{
    editorCreateForm.hidden = !editorCreateForm.hidden;
    editorNewBtn.setAttribute("aria-expanded", String(!editorCreateForm.hidden));
    if (!editorCreateForm.hidden) editorTitle.focus();
});
editorCreateForm.addEventListener("submit", (event)=>{
    event.preventDefault();
    send("create", editorTitle.value);
});
editorOpenFolderBtn.addEventListener("click", ()=>send("open"));
editorRefreshBtn.addEventListener("click", ()=>send("refresh"));
editorExportBtn.addEventListener("click", ()=>send("export"));
editorBackBtn.addEventListener("click", ()=>send("close"));
editorConversationToggle.addEventListener("click", ()=>{
    const open = editorConversation.hidden;
    if (open && indexOpen) setIndexOpen(false);
    showConversation(open);
});
editorDetectBtn.addEventListener("click", ()=>send("detect"));
editorProvider.addEventListener("change", ()=>{
    selectedAgent = editorProvider.value;
    providerChanged = true;
    renderModels();
});
function changeModel() {
    modelChoices.set(selectedAgent, {
        choice: editorModel.value,
        custom: editorCustomModel.value
    });
    editorCustomRow.hidden = editorModel.value !== customOption;
    renderEfforts();
    renderThread();
    updateSend();
}
editorModel.addEventListener("change", changeModel);
editorEffort.addEventListener("change", ()=>{
    effortChoices.set(threadKey(selectedAgent, selectedModel()), editorEffort.value);
});
editorCustomModel.addEventListener("input", changeModel);
editorPrompt.addEventListener("input", updateSend);
editorCancelBtn.addEventListener("click", ()=>{
    if (editorState.runId) send("cancel", editorState.runId);
});
editorSendForm.addEventListener("submit", (event)=>{
    event.preventDefault();
    if (editorSendBtn.disabled) return;
    const prompt = editInstruction ? `${editInstruction} Usa HTML, CSS y JS locales según haga falta y limita los cambios de estilo y comportamiento al bloque.\n${editorPrompt.value}` : editorPrompt.value;
    if (encoder.encode(prompt).byteLength > 65536) {
        if (editInstruction) {
            editHint.textContent = "La petición supera los 64 KiB";
            editHint.hidden = false;
        }
        showEditorIssue("La petición supera los 64 KiB");
        return;
    }
    const request = {
        provider: selectedAgent,
        model: selectedModel(),
        prompt,
        ...editTarget ? {
            pagePath: editTarget.path
        } : {},
        ...editorEffort.value ? {
            effort: editorEffort.value
        } : {}
    };
    submission = request;
    updateSend();
    send("send", request);
});
indexPanel.addEventListener("keydown", (event)=>{
    if (event.key === "Escape") {
        setIndexOpen(false);
        indexBtn.focus();
        return;
    }
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    const items = [
        ...indexList.querySelectorAll(".index-item")
    ];
    const at = items.indexOf(document.activeElement);
    if (at < 0) return;
    const nextAt = event.key === "ArrowDown" ? Math.min(items.length - 1, at + 1) : Math.max(0, at - 1);
    items[nextAt]?.focus();
    event.preventDefault();
});


const pages = document.getElementById("pages");
const rail = document.getElementById("bookScroll");
const frames = new Map();
const loadActivity = document.getElementById("loadActivity");
let opening = false, resourcesLoading = false, loadStarted, hideActivity;
function showActivity() {
    const visible = [], preload = [], labels = [];
    if (opening) labels.push("Abriendo libro");
    for (const frame of frames.values()) {
        if (frame.loadFailed || (frame.loaded && frame.measured)) continue;
        (frame.visible ? visible : preload).push(frame.pageNumber);
    }
    if (visible.length) labels.push("Cargando pág. " + visible.join(", "));
    if (preload.length) labels.push("Precarga pág. " + preload.join(", "));
    if (origin && resourcesLoading) labels.push("Cargando recursos");
    if (labels.length) {
        const text = labels.join(" · ");
        if (loadActivity.textContent === text) return;
        clearTimeout(hideActivity);
        loadStarted ??= performance.now();
        loadActivity.textContent = text;
        loadActivity.classList.add("busy");
        loadActivity.hidden = false;
    } else if (loadStarted !== undefined) {
        loadActivity.classList.remove("busy");
        loadActivity.textContent = "Última carga · " + Math.round(performance.now() - loadStarted) + " ms";
        loadStarted = undefined;
        hideActivity = setTimeout(() => loadActivity.hidden = true, 1500);
    }
    if (!origin && !opening) loadActivity.hidden = true;
}
let origin, editId = 0, pending = 0, wheelFrame = 0, seekFrame = 0;
let pageStart = 0, scrollTimer = 0, scrollPosition;
function send(command, value = null) {
    if (command === "goTo" || command === "seek" || command === "closeBook") {
        pending = 0;
        scrollPosition = undefined;
    } else if (command === "wheel" || command === "height" || command === "resize") {
        flushScroll();
    }
    window.ipc.postMessage(JSON.stringify([command, value]));
}
function flushScroll() {
    clearTimeout(scrollTimer);
    scrollTimer = 0;
    if (!scrollPosition) return;
    const position = scrollPosition;
    scrollPosition = undefined;
    send("scroll", position);
}
function sendSlot(target, height) {
    target.frame.contentWindow?.postMessage(["book-edit-slot",target.id,target.section,height],origin);
}
function positionForm() {
    if (editTarget?.top == null) return;
    const top = (editTarget.frame.y ?? 0) + editTarget.top;
    inline.style.top = top + "px";
    if (editTarget.reveal) {
        editTarget.reveal = false;
        const shift = top < 0 ? top : Math.max(0, top + inline.offsetHeight + 8 - pages.clientHeight);
        if (shift) queueWheel(shift);
    }
}
function layout(data, relocate) {
    pages.hidden = !data;
    for (const [id, frame] of frames) {
        if (origin === data?.origin && data?.items.some(item => item.id === id)) continue;
        if (editTarget?.frame === frame) setEditTarget();
        frame.remove();
        frame.indicator?.remove();
        frames.delete(id);
    }
    if (origin !== data?.origin) {
        pending = 0;
        scrollPosition = undefined;
    }
    origin = data?.origin;
    if (!data) return;
    if (Number(rail.max) !== data.max) rail.max = data.max;
    if (rail.disabled !== !data.max) rail.disabled = !data.max;
    pageStart = data.start;
    let railTop = data.top;
    for (const {id,path,y,scroll} of data.items) {
        let frame = frames.get(id);
        if (!frame) {
            frame = document.createElement("iframe");
            frame.pageNumber = state.book.pages.findIndex(p => p.id === id) + 1;
            frame.title = state.book.pages[frame.pageNumber - 1].title;
            frame.sandbox = "allow-scripts allow-same-origin";
            frame.src = origin + "/" + path + (data.edit ? "?edit" : "");
            frame.dataset.id = id;
            frame.indicator = document.createElement("div");
            frame.indicator.className = "frame-loading";
            frame.indicator.setAttribute("aria-hidden", "true");
            const label = document.createElement("span");
            label.textContent = "Cargando…";
            frame.indicator.append(label);
            frames.set(id,frame);
            frame.addEventListener("load", () => {
                if (!frame.isConnected || frame.contentDocument?.URL === "about:blank") return;
                frame.loaded = true;
                showActivity();
                if (frame.measured) return;
                setTimeout(() => {
                    if (!frame.measured && frame.isConnected) {
                        frame.loadFailed = true;
                        frame.indicator.hidden = true;
                        showActivity();
                        send("failed", [origin, id]);
                    }
                }, 250);
            });
            pages.append(frame, frame.indicator);
        }
        if (frame.y !== y) {
            frame.y = y;
            frame.style.transform = "translateY(" + y + "px)";
        }
        const visible = y > -data.viewport && y < data.viewport;
        if (frame.visible !== visible) {
            // Una página oculta puede desplazarse sin emitir book-scroll.
            if (visible) frame.applied = undefined;
            frame.visible = visible;
            frame.style.visibility = visible ? "visible" : "hidden";
        }
        if (frame.indicator) {
            frame.indicator.style.transform = frame.style.transform;
            frame.indicator.style.visibility = frame.style.visibility;
            frame.indicator.hidden = !!frame.measured || !!frame.loadFailed;
        }
        const anchor = id === state.targetPageId;
        const tabIndex = anchor ? 0 : -1;
        if (frame.tabIndex !== tabIndex) frame.tabIndex = tabIndex;
        const native = anchor && y === 0 && !!frame.measured;
        // La posición nativa puede haber avanzado desde que Rust preparó este layout.
        const preserve = native && frame.native && !relocate && frame.applied !== undefined;
        const position = preserve ? frame.applied : scroll;
        if (frame.native !== native || frame.applied !== position) {
            const move = frame.applied !== position ? position : null;
            frame.native = native;
            frame.applied = position;
            frame.contentWindow.postMessage(["book-set-scroll", move, native], origin);
        }
        if (anchor && preserve) railTop = pageStart + position;
    }
    if (!seekFrame && rail.valueAsNumber !== railTop) rail.valueAsNumber = railTop;
    positionForm();
}
let wheelTimer;
function releaseWheel() {
    pages.classList.remove("wheeling");
    clearTimeout(wheelTimer);
}
pages.addEventListener("pointermove", event => {
    if (event.movementX || event.movementY) releaseWheel();
});
function queueWheel(delta, overPage = false) {
    // WebView2 puede perder impulsos al cambiar de iframe bajo el puntero.
    if (overPage) {
        pages.classList.add("wheeling");
        clearTimeout(wheelTimer);
        wheelTimer = setTimeout(releaseWheel, 140);
    }
    pending += delta;
    if (wheelFrame) return;
    wheelFrame = requestAnimationFrame(() => {
        wheelFrame = 0;
        if (pending) send("wheel", pending);
        pending = 0;
    });
}
function syncScroll(frame, top) {
    if (!frame.native || !Number.isFinite(top) || top < 0 || top === frame.applied) return;
    frame.applied = top;
    if (!seekFrame) rail.valueAsNumber = pageStart + top;
    scrollPosition = [origin, frame.dataset.id, top];
    if (!scrollTimer) scrollTimer = setTimeout(flushScroll, 80);
}
window.addEventListener("message", event => {
    if (!origin || event.origin !== origin || !Array.isArray(event.data)) return;
    const frame = [...frames.values()].find(f => f.contentWindow === event.source);
    if (!frame) return;
    const id = frame.dataset.id;
    const [type,a,b] = event.data;
    switch (type) {
        case "book-height":
            if (b !== new URL(frame.src).pathname) {
                const linked = state.book.pages.find(p => "/" + p.path === b);
                if (linked && state.currentPageId === id) send("goTo", linked.id);
                frame.measured = undefined;
                frame.loaded = false;
                frame.loadFailed = false;
                showActivity();
                if (frame.indicator) frame.indicator.hidden = false;
                frame.contentWindow.location.replace(frame.src);
                return;
            }
            if (Number.isSafeInteger(a) && a > 0 && a < 1e9 && frame.measured !== a) {
                const firstMeasure = !frame.measured;
                if (firstMeasure) frame.applied = undefined;
                frame.measured = a;
                frame.loadFailed = false;
                if (firstMeasure) showActivity();
                if (frame.indicator) frame.indicator.hidden = true;
                if (firstMeasure && editTarget?.frame === frame) {
                    if (generatingSection) measureGenerationSlot();
                    else measureEditForm();
                }
                send("height", [origin, id, a]);
            }
            break;
        case "book-wheel":
            if (!Number.isFinite(a) || Math.abs(a)>1e6) return;
            syncScroll(frame, b);
            queueWheel(a, true);
            break;
        case "book-scroll":
            syncScroll(frame, a);
            break;
        case "link": {
            const page = state.book.pages.find(p => p.path === a);
            if (page) send("goTo",page.id);
            break;
        }
        case "book-edit":
            if (!["insert","regenerate"].includes(a) || typeof b!=="string" || b.length>2048 || !/^(?:0|\d+(?:\.\d+)*-\d+)$/.test(b)) return;
            handleEditorEvent({type:"edit",id:++editId,action:a,section:b,frame,reveal:true,
                path:state.book.pages.find(p=>p.id===id).path});
            break;
        case "book-edit-position":
            if (editTarget?.frame!==frame || a!==editTarget.id) return;
            if (b===null) return setEditTarget();
            if (Number.isSafeInteger(b)) {
                editTarget.top=b;
                positionForm();
            }
    }
});
rail.addEventListener("input", () => {
    pending = 0;
    if (seekFrame) return;
    seekFrame = requestAnimationFrame(() => {
        seekFrame = 0;
        send("seek", [rail.valueAsNumber, rail.value === rail.max]);
    });
});
function bookWheel(event) {
    if (event.ctrlKey || event.defaultPrevented || inline.contains(event.target)) return;
    event.preventDefault();
    const scale = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? rail.clientHeight : 1;
    queueWheel(event.deltaY * scale, event.currentTarget === pages);
}
rail.addEventListener("wheel", bookWheel, {passive:false});
pages.addEventListener("wheel", bookWheel, {passive:false});
new ResizeObserver(()=>{
    pages.style.height = rail.clientHeight + "px";
    if (rail.clientHeight) send("resize",rail.clientHeight);
}).observe(rail);
window.paint = data => {
    if (data.reader) opening = false;
    if (data.loading) opening = true;
    if ("resourcesLoading" in data) resourcesLoading = data.resourcesLoading;
    if (data.reader) render(data.reader);
    if (data.loading) loadingText.hidden = false;
    if ("layout" in data) layout(data.layout, data.relocate);
    if ("layout" in data || data.loading || "resourcesLoading" in data) showActivity();
    if (data.editor) renderEditor(data.editor);
    if (data.event) handleEditorEvent(data.event);
    if (data.live) handleLivePreview(data.live);
    if (data.error) reportFailure(data.error);
    if (data.issue) showEditorIssue(data.issue);
    if (data.issue) {
        submission = null;
        updateSend();
    }
};
window.addEventListener("keydown",event=>{
    if (event.ctrlKey && event.key.toLowerCase()==="o") {
        event.preventDefault();
        send("openBook");
    }
});
send("ready");
