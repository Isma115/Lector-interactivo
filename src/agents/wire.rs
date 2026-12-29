use super::*;
use std::{
    env,
    ffi::OsString,
    io::{BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
};
const TIMEOUT: &str = "El sondeo del agente superó los 10 segundos.";
const LIMIT: u64 = 2 * 1024 * 1024;

pub struct Installation {
    exe: PathBuf,
    script: Option<PathBuf>,
    path: OsString,
}

impl Installation {
    pub fn find(id: &str, project: &Path) -> Result<Self> {
        let entries: &[&str] = match id {
            "codex" => &["@openai/codex/bin/codex.js"],
            "claude" => &["@anthropic-ai/claude-code/cli.js"],
            "opencode" => &[
                "@opencode/cli/bin/opencode.exe",
                "opencode-ai/bin/opencode.exe",
                "opencode-ai/bin/opencode",
            ],
            "pi" => &[
                "@earendil-works/pi-coding-agent/dist/cli.js",
                "@mariozechner/pi-coding-agent/dist/cli.js",
            ],
            "hermes" => &[],
            _ => bail!("Agente desconocido"),
        };
        let dirs: Vec<_> = env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .filter(|p| p.is_absolute())
            .filter_map(|p| p.canonicalize().ok())
            .filter(|p| p.is_dir() && !p.starts_with(project))
            .collect();
        let path = env::join_paths(dirs.iter().map(|p| crate::display(p)))?;
        let file = |p: PathBuf| {
            p.canonicalize()
                .ok()
                .filter(|p| p.is_file() && !p.starts_with(project))
        };
        let node = dirs.iter().find_map(|p| file(p.join("node.exe")));
        for dir in dirs {
            if let Some(exe) = file(dir.join(format!("{id}.exe"))) {
                return Ok(Self {
                    exe,
                    script: None,
                    path,
                });
            }
            for entry in entries {
                if let Some(script) = file(dir.join("node_modules").join(entry)) {
                    if entry.ends_with(".exe") {
                        return Ok(Self {
                            exe: script,
                            script: None,
                            path,
                        });
                    }
                    if let Some(exe) = node {
                        return Ok(Self {
                            exe,
                            script: Some(script),
                            path,
                        });
                    }
                }
            }
        }
        bail!("No se encontró una instalación compatible fuera de la carpeta de autoría.")
    }

    fn command(&self, dir: &Path) -> Command {
        let mut cmd = Command::new(&self.exe);
        cmd.args(self.script.iter())
            .current_dir(dir)
            .env("PATH", &self.path)
            .creation_flags(0x08000000);
        cmd
    }

    pub fn capture(&self, args: &[&str], cwd: &Path, deadline: Instant) -> Result<String> {
        let mut child = piped(self.command(cwd).args(args))?;
        drop(child.stdin.take());
        let out = tail(child.stdout.take().unwrap());
        let err = tail(child.stderr.take().unwrap());
        ensure!(
            wait(&mut child, deadline)? || args[0] == "auth",
            "No se reconoce la versión de la CLI"
        );
        Ok(format!(
            "{}{}",
            out.recv_timeout(Duration::from_millis(100))
                .unwrap_or_default(),
            err.recv_timeout(Duration::from_millis(100))
                .unwrap_or_default()
        ))
    }
}

fn piped(cmd: &mut Command) -> Result<Child> {
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("No se pudo ejecutar la CLI")
}

fn tail(mut source: impl Read + Send + 'static) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut buf = [0; 4096];
        while let Ok(n) = source.read(&mut buf) {
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..n]);
            bytes.drain(..bytes.len().saturating_sub(4096));
        }
        let _ = tx.send(String::from_utf8_lossy(&bytes).into_owned());
    });
    rx
}

fn kill(child: &mut Child) {
    if child.try_wait().ok().flatten().is_some() {
        return;
    }
    if let Some(root) = env::var_os("SystemRoot")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        let _ = Command::new(root.join("System32/taskkill.exe"))
            .creation_flags(0x08000000)
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .output();
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn wait(child: &mut Child, deadline: Instant) -> Result<bool> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status.success());
        }
        if Instant::now() >= deadline {
            kill(child);
            bail!(TIMEOUT)
        }
        thread::sleep(Duration::from_millis(15));
    }
}

type Control = (Proxy, String, mpsc::Receiver<Value>);
struct Permission {
    key: Value,
    request: String,
    answers: Vec<(String, Value)>,
    deny: Value,
}

pub struct Wire {
    pub id: String,
    child: Child,
    frames: mpsc::Receiver<Result<Value>>,
    errors: mpsc::Receiver<String>,
    deadline: Option<Instant>,
    control: Option<Control>,
    sequence: u64,
    pending: Option<Permission>,
    pub interrupt: Value,
}

impl Drop for Wire {
    fn drop(&mut self) {
        kill(&mut self.child)
    }
}

impl Wire {
    pub fn open(
        id: &str,
        install: &Installation,
        dir: &Path,
        v: &Value,
        deadline: Option<Instant>,
        control: Option<Control>,
    ) -> Result<Self> {
        let mut cmd = install.command(dir);
        match id {
            "codex" => {
                cmd.arg("app-server");
            }
            "pi" => {
                cmd.args(["--mode", "rpc", "--no-session"]);
            }
            "claude" => {
                cmd.args([
                    "--print",
                    "--input-format",
                    "stream-json",
                    "--output-format",
                    "stream-json",
                    "--verbose",
                    "--include-partial-messages",
                    "--permission-prompt-tool",
                    "stdio",
                    "--no-session-persistence",
                ]);
                if let Some(model) = v["model"].as_str() {
                    cmd.arg(format!("--model={model}"));
                }
                if let Some(level) = v["effort"].as_str() {
                    cmd.args(["--effort", level]);
                }
            }
            _ => {
                cmd.arg("acp");
            }
        }
        Self::spawn(id, cmd, deadline, control)
    }

    fn spawn(
        id: &str,
        mut cmd: Command,
        deadline: Option<Instant>,
        control: Option<Control>,
    ) -> Result<Self> {
        let mut child = piped(&mut cmd)?;
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let errors = tail(child.stderr.take().unwrap());
        let (tx, frames) = mpsc::sync_channel(32);
        thread::spawn(move || {
            loop {
                let mut line = String::new();
                match (&mut output).take(LIMIT + 1).read_line(&mut line) {
                    Ok(0) => break,
                    Ok(n) if n <= LIMIT as usize => {
                        if line.trim().is_empty() {
                            continue;
                        }
                        let value = serde_json::from_str::<Value>(&line)
                            .ok()
                            .filter(Value::is_object)
                            .context("Protocolo de agente inválido");
                        let invalid = value.is_err();
                        if tx.send(value).is_err() || invalid {
                            break;
                        }
                    }
                    _ => {
                        let _ = tx.send(Err(anyhow::anyhow!(
                            "Mensaje del agente inválido o demasiado grande"
                        )));
                        break;
                    }
                }
            }
        });
        Ok(Self {
            id: id.into(),
            child,
            frames,
            errors,
            deadline,
            control,
            sequence: 0,
            pending: None,
            interrupt: Value::Null,
        })
    }

    pub fn close(&mut self) -> Result<()> {
        drop(self.child.stdin.take());
        let deadline = self
            .deadline
            .unwrap_or_else(|| Instant::now() + Duration::from_secs(5));
        ensure!(
            wait(&mut self.child, deadline)?,
            "El agente cerró con error"
        );
        Ok(())
    }

    pub fn send(&mut self, v: Value) -> Result<()> {
        let stdin = self.child.stdin.as_mut().context("Agente cerrado")?;
        writeln!(stdin, "{v}")?;
        Ok(())
    }

    pub fn emit(&self, mut e: Value) {
        if let Some((proxy, id, _)) = &self.control {
            e["runId"] = json!(id);
            let _ = proxy.send_event(Message::Agent(e));
        }
    }

    pub fn withdraw(&mut self, key: &Value) {
        if self.pending.as_ref().is_some_and(|p| p.key == *key) {
            self.pending = None;
            self.emit(json!({"type":"permissionResolved"}))
        }
    }

    pub fn ask(
        &mut self,
        key: Value,
        description: String,
        choices: Vec<(String, String, Value)>,
        deny: Value,
    ) -> Result<()> {
        let mut ids = std::collections::HashSet::new();
        if self.control.is_none()
            || self.pending.is_some()
            || description.is_empty()
            || choices.is_empty()
            || choices.len() > 30
            || choices.iter().any(|(id, label, _)| {
                id.is_empty() || id.len() > 256 || label.is_empty() || !ids.insert(id)
            })
        {
            return self.send(deny);
        }
        let request = Uuid::new_v4().to_string();
        let options: Vec<_> = choices.iter().map(|(id,label,_)|json!({"id":id,"label":label.chars().take(1000).collect::<String>()})).collect();
        self.emit(json!({"type":"permission","description":description.chars().take(4000).collect::<String>(),"requestId":request,"options":options}));
        self.pending = Some(Permission {
            key,
            request,
            answers: choices.into_iter().map(|(id, _, v)| (id, v)).collect(),
            deny,
        });
        Ok(())
    }

    pub fn next(&mut self) -> Result<Value> {
        loop {
            if let Some((_, _, rx)) = &self.control
                && let Ok(v) = rx.try_recv()
            {
                if v.is_null() {
                    if !self.interrupt.is_null() {
                        let interrupt = self.interrupt.take();
                        let _ = self.send(interrupt);
                    }
                    if let Some(p) = self.pending.take() {
                        let _ = self.send(p.deny);
                    }
                    bail!("cancelled")
                }
                if let Some(p) = self.pending.take() {
                    ensure!(v["requestId"] == p.request, "Permiso caducado");
                    let (_, answer) = p
                        .answers
                        .into_iter()
                        .find(|(id, _)| v["optionId"] == *id)
                        .context("Opción desconocida")?;
                    self.send(answer)?;
                }
            }
            ensure!(self.deadline.is_none_or(|t| Instant::now() < t), TIMEOUT);
            match self.frames.recv_timeout(Duration::from_millis(30)) {
                Ok(v) => return v,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    let err = self
                        .errors
                        .recv_timeout(Duration::from_millis(50))
                        .unwrap_or_default();
                    if !err.is_empty() {
                        bail!(diagnostic(&json!(err)))
                    }
                    bail!("El agente cerró sin confirmar el resultado del turno")
                }
                _ => {}
            }
        }
    }

    pub fn request(&mut self, method: &str, mut params: Value) -> Result<String> {
        self.sequence += 1;
        let id = format!("lector-{}", self.sequence);
        let frame = match self.id.as_str() {
            "claude" => {
                json!({"type":"control_request","request_id":id,"request":{"subtype":method}})
            }
            "pi" => {
                params["type"] = json!(method);
                params["id"] = json!(id);
                params
            }
            "codex" => json!({"id":id,"method":method,"params":params}),
            _ => json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}),
        };
        self.send(frame)?;
        Ok(id)
    }

    pub fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.request(method, params)?;
        loop {
            let mut f = self.next()?;
            if f["type"] == "control_response" && f["response"]["request_id"] == id {
                ensure!(
                    f["response"]["subtype"] == "success",
                    diagnostic(&f["response"]["error"])
                );
                return Ok(f["response"]["response"].take());
            }
            if f["id"] == id && f["method"].is_null() {
                ensure!(
                    f["error"].is_null() && f["success"] != false,
                    diagnostic(&f["error"])
                );
                return Ok(if self.id == "pi" {
                    f["data"].take()
                } else {
                    f["result"].take()
                });
            }
            if !f["method"].is_null() && !f["id"].is_null() {
                self.reject(&f)?
            }
        }
    }

    pub fn reject(&mut self, f: &Value) -> Result<()> {
        self.send(json!({"jsonrpc":"2.0","id":f["id"],"error":{"code":-32601,"message":"Solicitud no compatible"}}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_and_run_each_provider() -> Result<()> {
        let cwd = tempfile::tempdir()?;
        for id in IDS {
            let open = || {
                let mut cmd = Command::new(
                    PathBuf::from(env::var_os("SystemRoot").unwrap())
                        .join("System32/WindowsPowerShell/v1.0/powershell.exe"),
                );
                cmd.args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-File",
                    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mock-agent.ps1"),
                    id,
                ])
                .current_dir(cwd.path());
                Wire::spawn(
                    id,
                    cmd,
                    Some(Instant::now() + Duration::from_secs(10)),
                    None,
                )
            };
            let mut probe = open()?;
            let mut info = json!({});
            adapters::probe(&mut probe, &mut info, cwd.path())
                .with_context(|| format!("Sondeo {id}"))?;
            probe.close()?;
            let model = if id == "claude" {
                "default"
            } else {
                "local/test"
            };
            assert_eq!(info["models"], json!([model]), "{id}");
            let mut turn = open()?;
            adapters::turn(
                &mut turn,
                &json!({"model":model,"effort":"high","prompt":"Prueba"}),
                cwd.path(),
            )
            .with_context(|| format!("Turno {id}"))?;
            turn.close()?;
        }
        Ok(())
    }
}
