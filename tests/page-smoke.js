
if (window!==top && location.pathname.endsWith("/que-es-la-ia/index.html")) {
    addEventListener("DOMContentLoaded",()=>{
        const video=document.querySelector("video");
        const post=v=>parent.postMessage({test:v},"https://lector.localhost");
        if(location.search==="?edit"){
            const actions=document.querySelector("libi-editor-actions");
            if (actions?.shadowRoot.querySelectorAll("button").length===2){
                parent.postMessage(["book-edit","regenerate","1.1-3"],"https://lector.localhost");
            }
            return;
        }
        addEventListener("message", event => {
            if (event.source !== parent || event.origin !== "https://lector.localhost" || event.data?.type !== "test-scroll") return;
            if (event.data.check) {
                parent.postMessage({check: event.data.check, bottom: document.scrollingElement.scrollHeight - innerHeight - scrollY}, "https://lector.localhost");
                return;
            }
            if (event.data.edge) {
                window.scrollTo(0, document.scrollingElement.scrollHeight);
                requestAnimationFrame(() => {
                    parent.postMessage(["book-wheel", innerHeight + 20, window.scrollY], "https://lector.localhost");
                });
                return;
            }
            window.scrollTo(0, event.data.top);
        });
        document.getElementById("entrenarBtn").click();
        if(document.getElementById("umbral").value==="12") return post("ejercicio fallido");
        video.addEventListener("error",()=>post(video.error.message));
        video.addEventListener("loadedmetadata",()=>{video.muted=true;video.currentTime=video.duration-3;video.play().catch(e=>post(String(e)));});
        video.addEventListener("seeked",()=>post(video.currentTime>100 && !!video.videoWidth));
    });
}

