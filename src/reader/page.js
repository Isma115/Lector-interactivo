(() => {
if (window === top || !/^https:\/\/[0-9a-f-]+\.localhost$/.test(location.origin)) return;
const host = "https://lector.localhost";
const post = (type, ...args) => parent.postMessage([type, ...args], host);
let pageHeight = 0;
const reportHeight = () => {
    // Conservamos la altura provisional mientras falten dimensiones de imágenes.
    if (!pageHeight && document.readyState !== "complete" &&
        Array.from(document.images).some(img => img.loading !== "lazy" && !img.complete && !img.naturalWidth)) return;
    pageHeight = (document.scrollingElement ?? document.documentElement).scrollHeight;
    post("book-height", pageHeight, location.pathname);
};
addEventListener("load", reportHeight, {once:true});
function listen(type, handle) {
    addEventListener("message", event => {
        if (event.source === parent && event.origin === host && event.data?.[0] === type)
            handle(...event.data);
    });
}
addEventListener("DOMContentLoaded", () => {
    for (const img of document.images) {
        if (img.decoding === "auto") img.decoding = "async";
    }
    const style = document.createElement("style");
    style.textContent = "*{scrollbar-width:none!important} html{overscroll-behavior-y:none!important}";
    document.head.append(style);
    new ResizeObserver(reportHeight).observe(document.documentElement);
    reportHeight();
});
addEventListener("click", event => {
    const link = event.target.closest?.("a[href]");
    if (!link) return;
    const url = new URL(link.getAttribute("href"), location.href);
    if (url.origin === location.origin && url.pathname === location.pathname && url.hash) return;
    event.preventDefault();
    if (url.origin === location.origin) post("link", url.pathname.slice(1));
},true);
addEventListener("keydown", event => {
    if (event.isTrusted && event.ctrlKey && event.key.toLowerCase() === "o") {
        event.preventDefault();
        post("open");
    }
});
if (location.search === "?edit") {
    const edits = new WeakMap();
    window.addEventListener("click", (event)=>{
        if (!event.isTrusted) return;
        const edit = edits.get(event.composedPath()[0]);
        if (!edit) return;
        event.preventDefault();
        event.stopImmediatePropagation();
        edit();
    }, true);
    window.addEventListener("DOMContentLoaded", ()=>{
        const controls = new Map();
        const rowTag = "libi-editor-actions";
        const children = (parent)=>[
                ...parent.children
            ].filter((el)=>el.localName !== rowTag);
        let activeSlot;
        let lastTop = null;
        let highlighted = [];
        function reportEditPosition() {
            if (!activeSlot) return;
            const top = activeSlot.slot.isConnected ? Math.round(activeSlot.slot.getBoundingClientRect().top) : null;
            if (top !== lastTop) {
                lastTop = top;
                post("book-edit-position", activeSlot.id, top);
            }
        }
        function clearSectionHighlight() {
            for (const { el, outline, outlineOffset } of highlighted) {
                el.style.outline = outline;
                el.style.outlineOffset = outlineOffset;
            }
            highlighted = [];
        }
        function highlightSection(control) {
            clearSectionHighlight();
            if (!control?.first || !control.last) return;
            let elements = [
                control.first,
                control.last
            ];
            if (control.first === control.last) elements = [control.first];
            else if (control.first.parentElement && control.first.parentElement === control.last.parentElement) {
                const siblings = children(control.first.parentElement);
                const from = siblings.indexOf(control.first);
                const to = siblings.indexOf(control.last);
                if (from >= 0 && to >= from) elements = siblings.slice(from, to + 1);
            }
            for (const el of elements) {
                highlighted.push({
                    el,
                    outline: el.style.outline,
                    outlineOffset: el.style.outlineOffset
                });
                el.style.outline = "2px solid rgba(255, 184, 0, .55)";
                el.style.outlineOffset = "3px";
            }
        }
        function createActions() {
            const row = document.createElement(rowTag);
            row.style.cssText = "all:initial!important;display:block!important;grid-column:1/-1!important;flex:0 0 auto!important;position:relative!important;z-index:1!important";
            const slot = document.createElement("div");
            slot.hidden = true;
            const control = {
                row,
                slot,
                range: ""
            };
            const actions = document.createElement("div");
            actions.style.cssText = "display:flex;flex-wrap:wrap;justify-content:center;gap:8px;padding:12px 0";
            row.attachShadow({
                mode: "open"
            }).append(actions, slot);
            for (const action of [
                "insert",
                "regenerate"
            ]){
                const button = document.createElement("button");
                button.type = "button";
                button.textContent = action === "insert" ? "+ Añadir contenido con IA" : "Modificar con IA";
                button.style.cssText = "all:revert;padding:7px 16px;border:1px dashed #64748b;border-radius:20px;background:#f1f5ff;color:#243b72;font:600 14px system-ui;cursor:pointer";
                edits.set(button, ()=>post("book-edit", action, control.range));
                actions.append(button);
            }
            return control;
        }
        function syncActions() {
            if (!document.body) return;
            const blocks = new Map();
            const root = document.querySelector("main") ?? document.body;
            const heading = "h1,h2,h3,h4,h5,h6";
            const section = "section,article,[role=region],.section,.seccion,[data-section]";
            const standalone = section + ",figure,video,details,aside,div";
            function group(parent) {
                let first;
                let last;
                function flush() {
                    if (first && last) blocks.set(last, first);
                    first = last = undefined;
                }
                for (const el of children(parent)){
                    if (el.matches("script,style,link,template,noscript,nav,footer,[hidden],input[type=hidden]")) continue;
                    if (el.matches(standalone)) {
                        flush();
                        blocks.set(el, el);
                    } else {
                        if (el.matches(heading) && first && !(first === last && first.matches(".kicker"))) flush();
                        first ??= el;
                        last = el;
                    }
                }
                flush();
            }
            group(root);
            for (const el of document.querySelectorAll(section)){
                if (el !== root && !el.hasAttribute("hidden")) blocks.set(el, el);
            }
            for (const parent of root.querySelectorAll("div,article,section")){
                const parts = children(parent);
                const headings = parts.filter((el)=>el.matches(heading)).length;
                if (headings > 1 || headings && parts.some((el)=>el.matches(section))) group(parent);
                for (const part of parts){
                    if (part.matches("div:not([hidden])") && children(part).some((el)=>el.matches(heading))) {
                        blocks.set(part, part);
                    }
                }
            }
            if (!blocks.size) blocks.set(root, root);
            const liveRows = new Set();
            for (const [el, { row }] of controls){
                if (!blocks.has(el)) {
                    row.remove();
                    controls.delete(el);
                } else liveRows.add(row);
            }
            for (const row of document.querySelectorAll(rowTag)){
                if (!liveRows.has(row)) row.remove();
            }
            for (const [last, first] of blocks){
                const control = controls.get(last) ?? createActions();
                controls.set(last, control);
                control.first = first;
                control.last = last;
                if (activeSlot?.control === control) highlightSection(control);
                const { row } = control;
                const path = [];
                for(let el = first; el !== document.body && el.parentElement; el = el.parentElement){
                    path.unshift(children(el.parentElement).indexOf(el) + 1);
                }
                const end = last === document.body ? 0 : children(last.parentElement).indexOf(last) + 1;
                control.range = last === root ? "0" : path.join(".") + "-" + end;
                if (last === root) {
                    if (root.lastElementChild !== row) root.append(row);
                } else if (last.nextElementSibling !== row) last.after(row);
            }
        }
        listen("book-edit-slot", (_event, id, range, height)=>{
            if (!height) {
                if (activeSlot?.id !== id) return;
                activeSlot.slot.hidden = true;
                activeSlot = undefined;
                clearSectionHighlight();
                return;
            }
            if (activeSlot?.id !== id) {
                if (activeSlot) activeSlot.slot.hidden = true;
                clearSectionHighlight();
                const control = [
                    ...controls.values()
                ].find((control)=>control.range === range);
                if (!control) {
                    activeSlot = undefined;
                    post("book-edit-position", id, null);
                    return;
                }
                activeSlot = {
                    id,
                    slot: control.slot,
                    control
                };
                highlightSection(control);
                lastTop = null;
            }
            activeSlot.slot.style.height = `${height}px`;
            activeSlot.slot.hidden = false;
            reportHeight();
            reportEditPosition();
        });
        let pending = false;
        const observer = new MutationObserver((records)=>{
            if (pending || !records.some((record)=>record.type === "attributes" || [
                    ...record.addedNodes,
                    ...record.removedNodes
                ].some((node)=>node instanceof Element))) return;
            pending = true;
            requestAnimationFrame(()=>{
                pending = false;
                syncActions();
                reportEditPosition();
                observer.takeRecords();
            });
        });
        syncActions();
        observer.observe(document.documentElement, {
            childList: true,
            subtree: true,
            attributeFilter: [
                "hidden",
                "class",
                "role",
                "data-section"
            ]
        });
        new ResizeObserver(()=>{
            reportHeight();
            reportEditPosition();
        }).observe(document.documentElement);
        window.addEventListener("scroll", reportEditPosition, {
            passive: true
        });
    });
}
window.addEventListener("wheel", (event)=>{
    if (!event.isTrusted || event.ctrlKey || event.defaultPrevented) return;
    const scale = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? innerHeight : 1;
    const delta = event.deltaY * scale;
    if (!delta) return;
    for (const element of event.composedPath()){
        if (!(element instanceof HTMLElement) || element === document.scrollingElement) continue;
        if (element.scrollHeight <= element.clientHeight || !/^(auto|scroll)$/.test(getComputedStyle(element).overflowY)) continue;
        if (event.deltaY < 0 ? element.scrollTop > 0 : element.scrollTop + element.clientHeight < element.scrollHeight - 1) return;
    }
    event.preventDefault();
    // Un único contador para toda la ráfaga, incluso si cambia el marco bajo el puntero.
    post("book-wheel", delta);
}, {
    passive: false
});
let nativeScroll = false;
let appliedTop = 0;
listen("book-set-scroll", (_event, top, allowNative)=>{
    nativeScroll = allowNative;
    if (top !== null) {
        window.scrollTo({top, behavior: "instant"});
        appliedTop = window.scrollY;
    }
});
window.addEventListener("scroll", ()=>{
    if (!nativeScroll || window.scrollY === appliedTop) return;
    appliedTop = window.scrollY;
    post("book-scroll", appliedTop);
}, {passive: true});

})();
