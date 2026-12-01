use serde_json::{json, Value};
use std::io::{Read, Write};
use std::process::{Command, Stdio};

pub fn call(cmd: &str, params: Value) -> Result<Value, String> {
    let body = serde_json::to_vec(&json!({ "cmd": cmd, "params": params }))
        .map_err(|e| e.to_string())?;

    let mut child = Command::new("/usr/libexec/firefoxpwa-connector")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start firefoxpwa-connector: {e}"))?;

    {
        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        stdin
            .write_all(&(body.len() as u32).to_ne_bytes())
            .map_err(|e| e.to_string())?;
        stdin.write_all(&body).map_err(|e| e.to_string())?;
    } // stdin closes here

    let mut stdout = child.stdout.take().ok_or("no stdout")?;
    let mut len = [0u8; 4];
    stdout.read_exact(&mut len).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; u32::from_ne_bytes(len) as usize];
    stdout.read_exact(&mut buf).map_err(|e| e.to_string())?;
    let _ = child.wait();

    let response: Value = serde_json::from_slice(&buf).map_err(|e| e.to_string())?;
    if response["type"] == "Error" {
        return Err(response["data"].as_str().unwrap_or("unknown error").to_string());
    }
    Ok(response)
}

pub fn update_profile(
    id: &str,
    name: Option<String>,
    description: Option<String>,
) -> Result<(), String> {
    call(
        "UpdateProfile",
        json!({ "id": id, "name": name, "description": description }),
    )?;
    Ok(())
}