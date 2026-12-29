(async()=>{
    const wait = async check=>{
        for(let i=0;i<350;i++) {
            if(check()) return;
            await new Promise(resolve=>setTimeout(resolve,80));
        }
        throw new Error(String(check)+" "+errorText.textContent+" "+editorIssue.textContent);
    };
    const result = v=>window.ipc.postMessage(JSON.stringify(["smokeResult",v]));
    let video;
    window.addEventListener("message",e=>{if(e.data?.test!==undefined)video=e.data.test;});
    try {
        await wait(()=>!toolbar.hidden && document.querySelector(".is-current") && pages.clientHeight>0);
        const first=pagePosition.textContent;
        if (bookTitle.textContent === "Prueba de carga: 1 GB en 120 páginas") {
            const activity = document.getElementById("loadActivity");
            let preloadSeen = false, resourceSeen = false;
            new MutationObserver(() => {
                if (activity.hidden) return;
                preloadSeen ||= activity.textContent.includes("Precarga pág.");
                resourceSeen ||= activity.textContent.includes("Cargando recursos");
            }).observe(activity, {childList:true});
            const rail = document.getElementById("bookScroll");
            const wheel = deltaY => rail.dispatchEvent(new WheelEvent("wheel", {deltaY}));
            const frame = i => pages.querySelector('[data-id="pagina-'+String(i+1).padStart(3,"0")+'"]');
            // Todas las imágenes del libro de carga tienen las mismas dimensiones.
            await wait(()=>frame(0).measured > pages.clientHeight * 2);
            const height = frame(0).measured;
            await wait(()=>frame(2)?.measured===height);
            const last = 10;
            for (let i=0; i<last; i++) {
                wheel(height);
                if (i===2) {
                    // El servidor de prueba demora la entrega del HTML de la cuarta página.
                    await wait(()=>frame(3).visible && !frame(3).indicator.hidden);
                    frame(3).indicator.dispatchEvent(new WheelEvent("wheel", {deltaY:60,bubbles:true}));
                    await wait(()=>frame(3).y===-60);
                    await wait(()=>frame(3).native && frame(3).measured===height && frame(3).applied===60);
                    wheel(-60);
                    await wait(()=>frame(3).applied===0);
                }
                await wait(()=>frame(i+1).native && frame(i+1).measured===height);
                if (!frame(i+3) || frame(i-2) || pages.querySelectorAll("iframe").length > 5)
                    throw new Error("Precarga incorrecta en página "+(i+2));
            }
            for (let i=last; i>0; i--) {
                wheel(-120);
                await wait(()=>frame(i-1).tabIndex===0 && frame(i-1).applied!==undefined);
                if (frame(i+1).visible || frame(i+2) || (i>=3 && !frame(i-3)))
                    throw new Error("Precarga incorrecta al retroceder a página "+i);
                if (frame(i-1).applied - frame(i-1).y !== height-120)
                    throw new Error("Salto a página "+i+" en "+frame(i-1).applied);
                wheel(120-height);
                await wait(()=>frame(i-1).native);
            }
            await wait(()=>activity.hidden);
            const start = height - pages.clientHeight - 445;
            wheel(start);
            await wait(()=>frame(0).applied === start);
            await new Promise(resolve=>setTimeout(resolve,200));
            for (const delta of [120,-120]) {
                const before = rail.valueAsNumber;
                for (let i=0;i<15;i++) {
                    window.ipc.postMessage(JSON.stringify(["smokeWheel",delta]));
                    await new Promise(resolve=>setTimeout(resolve,12));
                }
                await new Promise(resolve=>setTimeout(resolve,700));
                if (Math.abs(rail.valueAsNumber-before-15*delta)>2)
                    throw new Error("Rueda sobre el documento: "+(rail.valueAsNumber-before)+" de "+15*delta+" px");
            }
            if (!preloadSeen || !resourceSeen) throw new Error("Faltan avisos de precarga o recursos");
            return result(true);
        }
        indexBtn.click();
        await wait(()=>!indexPanel.hidden && indexList.children.length>1);
        indexList.children[1].firstElementChild.click();
        await wait(()=>loadingText.hidden && pagePosition.textContent!==first && indexPanel.hidden && errorBox.hidden);
        await wait(()=>video!==undefined);
        if(video!==true)throw new Error("Vídeo: "+video);
        const rail = document.getElementById("bookScroll");
        const second = pagePosition.textContent;
        const frame = pages.querySelector('iframe[tabindex="0"]');
        const origin = new URL(frame.src).origin;
        const pageStart = rail.valueAsNumber;
        let paints = 0;
        const paint = window.paint;
        window.paint = data => {
            if (data.relocate) paints++;
            paint(data);
        };
        for (const top of [120, 240, 360, 480, 600, 480, 360]) {
            frame.contentWindow.postMessage({type:"test-scroll", top}, origin);
            await wait(()=>rail.valueAsNumber===pageStart+top);
        }
        if (paints) throw new Error("El desplazamiento dentro de la página pidió recolocar los marcos");
        frame.contentWindow.postMessage({type:"test-scroll", edge:true}, origin);
        await wait(()=>pagePosition.textContent!==second && loadingText.hidden);
        // Una página oculta puede cambiar su desplazamiento sin avisar al lector.
        const bottoms = {};
        window.addEventListener("message", event => {
            if (event.source === frame.contentWindow && event.origin === origin && event.data?.check)
                bottoms[event.data.check] = event.data.bottom;
        });
        frame.contentWindow.postMessage({type:"test-scroll", top:0}, origin);
        frame.contentWindow.postMessage({type:"test-scroll", check:"hidden"}, origin);
        await wait(()=>bottoms.hidden > 0);
        rail.dispatchEvent(new WheelEvent("wheel", {deltaY:-120}));
        await wait(()=>pagePosition.textContent===second);
        frame.contentWindow.postMessage({type:"test-scroll", check:"visible"}, origin);
        await wait(()=>bottoms.visible !== undefined);
        if (Math.abs(bottoms.visible)>1) throw new Error("Salto al volver a la página anterior: "+bottoms.visible);
        indexBtn.click();
        indexList.children[1].firstElementChild.click();
        await wait(()=>pagePosition.textContent===second && loadingText.hidden);
        window.paint = paint;
        prevBtn.click();
        await wait(()=>pagePosition.textContent===first && loadingText.hidden);
        nextBtn.click();
        await wait(()=>pagePosition.textContent!==first && loadingText.hidden);
        window.ipc.postMessage(JSON.stringify(["toggle",null]));
        await wait(()=>!editorProject.hidden && editorDetectBtn.disabled && !editorRefreshBtn.disabled);
        if (editorBackBtn.disabled || editorPrompt.disabled) throw new Error("El sondeo bloqueó los controles");
        await wait(()=>!document.getElementById("inline").hidden && editorPrompt.placeholder.includes("cambiar"));
        const beforeWheel = rail.valueAsNumber;
        rail.dispatchEvent(new WheelEvent("wheel", {deltaY: 120}));
        await wait(()=>rail.valueAsNumber > beforeWheel);
        if (!editorDetectBtn.disabled) throw new Error("El desplazamiento esperó a que terminaran las CLI");
        await wait(()=>editorModel.options.length>1);
        dismissEdit.click();
        editorConversationToggle.click();
        await wait(()=>!editorConversation.hidden && editorSendForm.parentElement===editorConversation);
        editorModel.value="prueba";
        editorModel.dispatchEvent(new Event("change"));
        if(editorEffort.disabled)throw new Error("Nivel no disponible");
        const old = document.querySelector("iframe").src;
        editorRefreshBtn.click();
        await wait(()=>!editorRefreshBtn.disabled && document.querySelector("iframe")?.src.includes("?edit") && document.querySelector("iframe").src!==old);
        await wait(()=>!editorBackBtn.disabled);
        editorDetectBtn.click();
        await wait(()=>editorDetectBtn.disabled);
        editorBackBtn.click();
        await wait(()=>!startPanel.hidden && !document.querySelector("iframe"));
        result(true);
    }catch(error){result(String(error))}
})();
