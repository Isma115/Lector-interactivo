use super::*;
fn config<'a>(v: &'a Value, category: &str) -> &'a Value {
    list(&v["configOptions"])
        .iter()
        .find(|c| c["category"] == category && c["type"] == "select")
        .unwrap_or(&Value::Null)
}
fn options(v: &Value) -> Vec<Value> {
    let mut values = Vec::new();
    for opt in list(&v["options"]) {
        if opt["value"].is_string() {
            values.push(opt["value"].clone())
        } else {
            values.extend(options(opt))
        }
    }
    values
}
fn init(w: &mut Wire, cwd: &Path) -> Result<Value> {
    match w.id.as_str() {
        "codex" => {
            w.call(
                "initialize",
                json!({"clientInfo":{"name":"lector_interactivo","version":"0.1.0"}}),
            )?;
            w.send(json!({"method":"initialized","params":{}}))?;
            Ok(Value::Null)
        }
        "claude" => w.call("initialize", json!({})),
        "pi" => Ok(Value::Null),
        _ => {
            let hello=w.call("initialize",json!({"protocolVersion":1,"clientCapabilities":{},"clientInfo":{"name":"lector-interactivo","version":"0.1.0"}}))?;
            ensure!(hello["protocolVersion"] == 1, "El agente no habla ACP v1");
            let mut session = w.call(
                "session/new",
                json!({"cwd":crate::display(cwd),"mcpServers":[]}),
            )?;
            ensure!(
                !s(&session["sessionId"]).is_empty(),
                "No se pudo crear una sesión ACP"
            );
            let model = config(&session, "model");
            let models = if model.is_null() {
                list(&session["models"]["availableModels"])
                    .iter()
                    .map(|m| m["modelId"].clone())
                    .collect()
            } else {
                options(model)
            };
            session["available"] = json!(models);
            Ok(session)
        }
    }
}
pub fn probe(w: &mut Wire, info: &mut Value, cwd: &Path) -> Result<()> {
    let init = init(w, cwd)?;
    let mut efforts = json!({});
    let mut models = Vec::new();
    let mut add = |id: String, levels: Value, default: bool| {
        if id.is_empty() {
            return;
        }
        if default {
            efforts[""] = levels.clone()
        }
        efforts[&id] = levels;
        models.push(id)
    };
    info["customModel"] = json!(true);
    match w.id.as_str() {
        "codex" => {
            let a = w.call("account/read", json!({"refreshToken":false}))?;
            ensure!(
                a["requiresOpenaiAuth"] != true || !a["account"].is_null(),
                "Codex requiere autenticación"
            );
            let mut params = json!({"limit":100});
            for _ in 0..5 {
                let page = w.call("model/list", params.clone())?;
                for m in list(&page["data"]) {
                    let levels: Vec<_> = list(&m["supportedReasoningEfforts"])
                        .iter()
                        .filter_map(|l| l.get("reasoningEffort").unwrap_or(l).as_str())
                        .collect();
                    add(
                        s(m.get("model").unwrap_or(&m["id"])).into(),
                        json!(levels),
                        m["isDefault"] == true,
                    );
                }
                if s(&page["nextCursor"]).is_empty() {
                    break;
                }
                params["cursor"] = page["nextCursor"].clone();
            }
        }
        "claude" => {
            ensure!(
                init["account"]["authMethod"] != "none" && init["account"]["loggedIn"] != false,
                "Claude Code requiere autenticación"
            );
            for m in list(&init["models"]) {
                let id = s(m.get("value").unwrap_or(&m["id"]));
                add(
                    id.into(),
                    json!(list(&m["supportedEffortLevels"])),
                    id == "default",
                );
            }
        }
        "pi" => {
            let state = w.call("get_state", json!({}))?;
            let current = &state["model"];
            for m in list(&w.call("get_available_models", json!({}))?["models"]) {
                let id = format!("{}/{}", s(&m["provider"]), s(&m["id"]));
                add(
                    id,
                    if m["reasoning"] == true {
                        json!(["off", "minimal", "low", "medium", "high", "xhigh"])
                    } else {
                        json!([])
                    },
                    current["id"] == m["id"] && current["provider"] == m["provider"],
                );
            }
            ensure!(!models.is_empty(), "Pi requiere autenticación");
        }
        _ => {
            info["customModel"] = json!(false);
            models = list(&init["available"])
                .iter()
                .filter_map(|m| m.as_str().map(String::from))
                .collect();
            efforts["*"] = json!(options(config(&init, "thought_level")));
        }
    }
    info["models"] = json!(models);
    info["efforts"] = efforts;
    Ok(())
}
fn delta(w: &Wire, v: &Value) {
    if !s(v).is_empty() {
        w.emit(json!({"type":"delta","text":v}))
    }
}
fn activity(w: &Wire, label: &str) {
    w.emit(json!({"type":"activity","label":label.chars().take(1000).collect::<String>()}))
}
fn lines(parts: &[&str]) -> String {
    parts
        .iter()
        .copied()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
pub fn turn(w: &mut Wire, v: &Value, cwd: &Path) -> Result<()> {
    let init = init(w, cwd)?;
    match w.id.as_str() {
        "codex" => codex(w, v, cwd),
        "claude" => claude(w, v),
        "pi" => pi(w, v),
        _ => acp(w, v, init),
    }
}
fn codex(w: &mut Wire, v: &Value, cwd: &Path) -> Result<()> {
    let mut params = json!({"cwd":crate::display(cwd),"ephemeral":true});
    if v["model"].is_string() {
        params["model"] = v["model"].clone()
    }
    let result = w.call("thread/start", params)?;
    let thread = &result["thread"]["id"];
    ensure!(
        !s(thread).is_empty(),
        "Codex no devolvió un identificador de hilo"
    );
    let mut input =
        json!({"threadId":thread,"input":[{"type":"text","text":v["prompt"],"text_elements":[]}]});
    if let Some(level) = v.get("effort") {
        input["effort"] = level.clone()
    }
    let started = w.request("turn/start", input)?;
    let mut turn = Value::Null;
    let mut changes = HashMap::new();
    let mut streamed = false;
    let mut error = None;
    loop {
        let f = w.next()?;
        let p = &f["params"];
        let item = &p["item"];
        let id = &f["id"];
        let method = s(&f["method"]);
        if (id == &started && method.is_empty())
            || (method == "turn/started" && &p["threadId"] == thread)
        {
            ensure!(f["error"].is_null(), diagnostic(&f["error"]));
            turn = if method.is_empty() {
                f["result"]["turn"]["id"].clone()
            } else {
                p["turn"]["id"].clone()
            };
            w.interrupt = json!({"method":"turn/interrupt","id":"stop","params":{"threadId":thread,"turnId":turn}});
            continue;
        }
        let current = &p["threadId"] == thread
            && (turn.is_null() || p["turnId"].is_null() || p["turnId"] == turn);
        if !id.is_null() && !method.is_empty() {
            let command = method == "item/commandExecution/requestApproval";
            if !command && method != "item/fileChange/requestApproval" {
                w.reject(&f)?;
                continue;
            }
            let target = if command {
                lines(&[s(&p["command"]), s(&p["cwd"])])
            } else {
                changes
                    .get(s(&p["itemId"]))
                    .cloned()
                    .unwrap_or_else(|| s(&p["grantRoot"]).to_string())
            };
            let reply = |choice: &str| json!({"id":id,"result":{"decision":choice}});
            let offered = |o: &str| {
                p["availableDecisions"]
                    .as_array()
                    .map_or(o != "acceptForSession", |a| a.iter().any(|k| k == o))
            };
            let reject = if offered("decline") {
                "decline"
            } else if offered("cancel") {
                "cancel"
            } else {
                w.reject(&f)?;
                continue;
            };
            if !current
                || target.is_empty()
                || !p["networkApprovalContext"].is_null()
                || !p["additionalPermissions"].is_null()
            {
                w.send(reply(reject))?;
                continue;
            }
            if command
                && let Some(ok) = ["accept", "acceptForSession"]
                    .into_iter()
                    .find(|x| offered(x))
            {
                w.send(reply(ok))?;
                continue;
            }
            let choices = [
                ("accept", "Aprobar esta vez"),
                ("acceptForSession", "Aprobar durante la sesión"),
                ("decline", "Denegar"),
                ("cancel", "Cancelar"),
            ]
            .into_iter()
            .filter(|(k, _)| offered(k))
            .map(|(k, l)| (k.into(), l.into(), reply(k)))
            .collect();
            w.ask(
                id.clone(),
                lines(&[
                    if command {
                        "Ejecutar comando"
                    } else {
                        "Modificar archivos"
                    },
                    &target,
                    s(&p["reason"]),
                ]),
                choices,
                reply(reject),
            )?;
            continue;
        }
        if !current {
            continue;
        }
        match method {
            "item/agentMessage/delta" => {
                streamed = true;
                delta(w, &p["delta"])
            }
            "item/started" => match s(&item["type"]) {
                "fileChange" => {
                    if changes.len() < 1000 {
                        changes.insert(
                            s(&item["id"]).to_owned(),
                            list(&item["changes"])
                                .iter()
                                .take(20)
                                .map(|p| s(&p["path"]))
                                .collect::<Vec<_>>()
                                .join("\n"),
                        );
                    }
                    activity(w, "Modificando archivos")
                }
                "commandExecution" => activity(w, "Ejecutando un comando"),
                "mcpToolCall" => activity(w, "Usando una herramienta"),
                _ => {}
            },
            "item/completed" => {
                if item["type"] == "agentMessage" {
                    if !streamed {
                        delta(w, &item["text"])
                    }
                    streamed = false
                }
                changes.remove(s(&item["id"]));
            }
            "serverRequest/resolved" => w.withdraw(&p["requestId"]),
            "error" if p["willRetry"] != true => error = Some(diagnostic(&p["error"])),
            "turn/completed" if turn.is_null() || p["turn"]["id"] == turn => {
                ensure!(
                    p["turn"]["status"] == "completed",
                    error.unwrap_or_else(|| diagnostic(&p["turn"]["error"]))
                );
                return Ok(());
            }
            _ => {}
        }
    }
}
fn claude(w: &mut Wire, v: &Value) -> Result<()> {
    w.interrupt =
        json!({"type":"control_request","request_id":"stop","request":{"subtype":"interrupt"}});
    w.send(json!({"type":"user","client_composed":true,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"text","text":v["prompt"]}]}}))?;
    let mut streamed = false;
    let mut error = None;
    loop {
        let f = w.next()?;
        let id = &f["request_id"];
        match s(&f["type"]) {
            "control_request" => {
                let r = &f["request"];
                if r["subtype"] != "can_use_tool" {
                    w.send(json!({"type":"control_response","response":{"request_id":id,"subtype":"error","error":"Solicitud no compatible"}}))?;
                    continue;
                }
                let tool = s(&r["tool_name"]);
                let input = &r["input"];
                let target = ["file_path", "path", "command", "pattern", "url", "query"]
                    .into_iter()
                    .find_map(|k| input[k].as_str())
                    .unwrap_or_default();
                let reply = |v: Value| json!({"type":"control_response","response":{"subtype":"success","request_id":id,"response":v}});
                let allow = reply(json!({"behavior":"allow","updatedInput":input}));
                let deny = reply(
                    json!({"behavior":"deny","message":"Permiso denegado en LectorInteractivo"}),
                );
                if target.is_empty() || tool.is_empty() || tool == "AskUserQuestion" {
                    w.send(deny)?
                } else if matches!(tool, "Bash" | "PowerShell") && !s(&input["command"]).is_empty()
                {
                    w.send(allow)?
                } else {
                    w.ask(
                        id.clone(),
                        lines(&[tool, target, s(&r["decision_reason"])]),
                        vec![
                            ("allow".into(), "Permitir esta vez".into(), allow),
                            ("deny".into(), "Denegar".into(), deny.clone()),
                        ],
                        deny,
                    )?
                }
            }
            "control_cancel_request" => w.withdraw(id),
            "stream_event" if f["event"]["delta"]["type"] == "text_delta" => {
                streamed = true;
                delta(w, &f["event"]["delta"]["text"])
            }
            "assistant" => {
                if !f["error"].is_null() {
                    error = Some(diagnostic(&f["error"]))
                }
                for p in list(&f["message"]["content"]) {
                    if !streamed && p["type"] == "text" {
                        delta(w, &p["text"])
                    }
                    if p["type"] == "tool_use" {
                        activity(w, s(&p["name"]))
                    }
                }
                streamed = false;
            }
            "result" => {
                ensure!(
                    error.is_none() && f["is_error"] != true && f["subtype"] == "success",
                    error.unwrap_or_else(|| diagnostic(&f))
                );
                if !list(&f["permission_denials"]).is_empty() {
                    activity(
                        w,
                        "Claude Code denegó una acción según sus permisos configurados",
                    )
                }
                return Ok(());
            }
            _ => {}
        }
    }
}
fn pi(w: &mut Wire, v: &Value) -> Result<()> {
    if let Some(model) = v["model"].as_str() {
        let (provider, id) = model
            .split_once('/')
            .filter(|(_, id)| !id.is_empty())
            .context("Usa el formato proveedor/modelo")?;
        w.call("set_model", json!({"provider":provider,"modelId":id}))?;
    }
    if let Some(level) = v.get("effort") {
        w.call("set_thinking_level", json!({"level":level}))?;
        ensure!(
            w.call("get_state", json!({}))?["thinkingLevel"] == *level,
            "Pi no admite este nivel"
        );
    }
    w.interrupt = json!({"type":"abort","id":"stop"});
    let prompt = w.request("prompt", json!({"message":v["prompt"]}))?;
    let mut streamed = false;
    let mut error = None;
    loop {
        let f = w.next()?;
        let event = &f["assistantMessageEvent"];
        let m = &f["message"];
        match s(&f["type"]) {
            "response" if f["id"] == prompt && f["success"] != true => {
                bail!(diagnostic(&f["error"]))
            }
            "message_update" if event["type"] == "text_delta" => {
                streamed = true;
                delta(w, &event["delta"])
            }
            "message_end" if m["role"] == "assistant" => {
                if matches!(s(&m["stopReason"]), "error" | "aborted") {
                    error = Some(diagnostic(&m["errorMessage"]))
                }
                if !streamed {
                    for p in list(&m["content"]) {
                        if p["type"] == "text" {
                            delta(w, &p["text"])
                        }
                    }
                }
                streamed = false;
            }
            "tool_execution_start" => activity(w, s(&f["toolName"])),
            "extension_ui_request" => {
                let id = &f["id"];
                let reply = |mut v: Value| {
                    v["type"] = json!("extension_ui_response");
                    v["id"] = id.clone();
                    v
                };
                let confirm = f["method"] == "confirm";
                let deny = reply(if confirm {
                    json!({"confirmed":false})
                } else {
                    json!({"cancelled":true})
                });
                let desc = lines(&[s(&f["title"]), s(m)]);
                if !f["timeout"].is_null() || !matches!(s(&f["method"]), "select" | "confirm") {
                    w.send(deny)?;
                    continue;
                }
                let choices = if confirm {
                    vec![
                        (
                            "yes".into(),
                            "Confirmar".into(),
                            reply(json!({"confirmed":true})),
                        ),
                        ("no".into(), "Denegar".into(), deny.clone()),
                    ]
                } else {
                    list(&f["options"])
                        .iter()
                        .enumerate()
                        .map(|(i, l)| (i.to_string(), s(l).into(), reply(json!({"value":l}))))
                        .collect()
                };
                w.ask(id.clone(), desc, choices, deny)?;
            }
            "agent_end" => {
                if let Some(e) = error {
                    bail!(e)
                }
                return Ok(());
            }
            _ => {}
        }
    }
}
fn acp(w: &mut Wire, v: &Value, mut session: Value) -> Result<()> {
    let sid = session["sessionId"].clone();
    if let Some(model) = v["model"].as_str() {
        ensure!(
            list(&session["available"]).contains(&v["model"]),
            "Modelo ACP no anunciado"
        );
        let key = &config(&session, "model")["id"];
        if key.is_string() {
            session = w.call(
                "session/set_config_option",
                json!({"sessionId":sid,"configId":key,"value":model}),
            )?;
            ensure!(
                config(&session, "model")["currentValue"] == model,
                "No se pudo aplicar el modelo"
            );
        } else {
            w.call(
                "session/set_model",
                json!({"sessionId":sid,"modelId":model}),
            )?;
        }
    }
    if let Some(level) = v.get("effort") {
        let thought = config(&session, "thought_level");
        ensure!(
            options(thought).contains(level),
            "Nivel no admitido por el modelo ACP"
        );
        let reply = w.call(
            "session/set_config_option",
            json!({"sessionId":sid,"configId":thought["id"],"value":level}),
        )?;
        ensure!(
            config(&reply, "thought_level")["currentValue"] == *level,
            "No se aplicó el nivel de razonamiento"
        );
    }
    w.interrupt = json!({"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":sid}});
    let prompt = w.request(
        "session/prompt",
        json!({"sessionId":sid,"prompt":[{"type":"text","text":v["prompt"]}]}),
    )?;
    loop {
        let f = w.next()?;
        let p = &f["params"];
        let update = &p["update"];
        let id = &f["id"];
        if f["method"].is_null() && id == &prompt {
            ensure!(f["result"]["stopReason"] == "end_turn", diagnostic(&f));
            return Ok(());
        }
        if f["method"] == "session/request_permission" && !id.is_null() {
            let reply = |o: Value| json!({"id":id,"jsonrpc":"2.0","result":{"outcome":o}});
            let deny = reply(json!({"outcome":"cancelled"}));
            if p["sessionId"] != sid {
                w.send(deny)?;
                continue;
            }
            let tool = &p["toolCall"];
            let input = &tool["rawInput"];
            let paths = list(&tool["locations"])
                .iter()
                .take(20)
                .map(|p| s(&p["path"]))
                .collect::<Vec<_>>()
                .join("\n");
            let desc = lines(&[
                s(&tool["title"]),
                s(&input["command"]),
                s(&input["path"]),
                s(&input["file_path"]),
                &paths,
            ]);
            let mut approve = None;
            let mut choices = vec![];
            for o in list(&p["options"]) {
                if !matches!(
                    s(&o["kind"]),
                    "allow_once" | "allow_always" | "reject_once" | "reject_always"
                ) {
                    continue;
                }
                let key = s(&o["optionId"]);
                if key.is_empty() || s(&o["name"]).is_empty() {
                    continue;
                }
                let answer = reply(json!({"outcome":"selected","optionId":key}));
                if tool["kind"] == "execute" && o["kind"] == "allow_once" {
                    approve = Some(answer.clone())
                }
                choices.push((key.into(), s(&o["name"]).into(), answer));
            }
            if let Some(a) = approve {
                w.send(a)?
            } else {
                w.ask(id.clone(), desc, choices, deny)?
            }
        } else if !id.is_null() {
            w.reject(&f)?
        } else if p["sessionId"] == sid && f["method"] == "session/update" {
            match s(&update["sessionUpdate"]) {
                "agent_message_chunk" if update["content"]["type"] == "text" => {
                    delta(w, &update["content"]["text"])
                }
                "tool_call" | "tool_call_update" => activity(w, s(&update["title"])),
                _ => {}
            }
        }
    }
}
