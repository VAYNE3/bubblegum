//! Adds this app's MCP server to the other apps' settings, and takes it out
//! again. Everything else in their files stays as it was.

use super::mcp;
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use specta::Type;
use std::path::{Path, PathBuf};
use toml_edit::{Array, DocumentMut, Item, Table};

const NAME: &str = "bubblegum";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum NoteClient {
    Claude,
    /// ChatGPT's app and Codex, which read the same file.
    ChatGpt,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Type)]
pub struct NoteConnection {
    pub client: NoteClient,
    /// Whether the app looks to be on this computer.
    pub installed: bool,
    pub connected: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct NoteConnections {
    pub clients: Vec<NoteConnection>,
    /// Adds the notes to Claude Code, in a terminal.
    pub claude_code_command: String,
    /// The settings other MCP apps take.
    pub json: String,
}

impl NoteClient {
    const ALL: [Self; 2] = [Self::Claude, Self::ChatGpt];

    fn file(self) -> Option<PathBuf> {
        match self {
            Self::Claude => dirs::config_dir()
                .map(|dir| dir.join("Claude").join("claude_desktop_config.json")),
            Self::ChatGpt => std::env::var_os("CODEX_HOME")
                .map(PathBuf::from)
                .or_else(|| dirs::home_dir().map(|dir| dir.join(".codex")))
                .map(|dir| dir.join("config.toml")),
        }
    }
}

/// This app, as another one should start it.
fn command() -> Result<String> {
    let path = std::env::current_exe()?;
    // macOS runs a fresh download from a made-up folder that changes.
    if path.to_string_lossy().contains("/AppTranslocation/") {
        return Err(anyhow!("Move Bubblegum to the Applications folder first"));
    }
    path.to_str()
        .map(str::to_string)
        .ok_or_else(|| anyhow!("The app is in a folder with an unreadable name"))
}

fn read(path: &Path) -> Result<String> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        text => text.with_context(|| format!("{} can't be read", path.display())),
    }
}

/// Written aside and moved into place, so the file is never half there.
fn write(path: &Path, text: &str) -> Result<()> {
    // A linked file stays a link.
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let dir = path.parent().ok_or_else(|| anyhow!("There is no folder"))?;
    std::fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    std::io::Write::write_all(&mut file, text.as_bytes())?;
    if let Ok(before) = std::fs::metadata(&path) {
        file.as_file().set_permissions(before.permissions())?;
    }
    file.persist(&path)?;
    Ok(())
}

/// The file with the server set to `command`, or without it for `None`.
fn edit_json(text: &str, command: Option<&str>) -> Result<String> {
    let mut config: Value = if text.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(text).context("Claude's settings file is not valid JSON")?
    };
    let root = config
        .as_object_mut()
        .ok_or_else(|| anyhow!("Claude's settings file has an unknown form"))?;
    if let Some(command) = command {
        root.entry("mcpServers")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| anyhow!("Claude's settings file has an unknown form"))?
            .insert(
                NAME.into(),
                json!({"command": command, "args": [mcp::FLAG]}),
            );
    } else if let Some(servers) = root.get_mut("mcpServers").and_then(Value::as_object_mut) {
        servers.remove(NAME);
    }
    Ok(serde_json::to_string_pretty(&config)? + "\n")
}

fn edit_toml(text: &str, command: Option<&str>) -> Result<String> {
    let mut config: DocumentMut = text
        .parse()
        .context("ChatGPT's settings file is not valid TOML")?;
    if let Some(command) = command {
        let servers = config.entry("mcp_servers").or_insert_with(|| {
            let mut table = Table::new();
            table.set_implicit(true);
            Item::Table(table)
        });
        let servers = servers
            .as_table_like_mut()
            .ok_or_else(|| anyhow!("ChatGPT's settings file has an unknown form"))?;
        let mut server = Table::new();
        server["command"] = toml_edit::value(command);
        server["args"] = toml_edit::value(Array::from_iter([mcp::FLAG]));
        servers.insert(NAME, Item::Table(server));
    } else if let Some(servers) = config
        .get_mut("mcp_servers")
        .and_then(Item::as_table_like_mut)
    {
        servers.remove(NAME);
    }
    Ok(config.to_string())
}

fn edit(client: NoteClient, text: &str, command: Option<&str>) -> Result<String> {
    match client {
        NoteClient::Claude => edit_json(text, command),
        NoteClient::ChatGpt => edit_toml(text, command),
    }
}

/// The command the client starts now, if it knows this server.
fn connected_command(client: NoteClient, text: &str) -> Option<String> {
    match client {
        NoteClient::Claude => serde_json::from_str::<Value>(text)
            .ok()?
            .get("mcpServers")?
            .get(NAME)?
            .get("command")?
            .as_str()
            .map(str::to_string),
        NoteClient::ChatGpt => text
            .parse::<DocumentMut>()
            .ok()?
            .get("mcp_servers")?
            .get(NAME)?
            .get("command")?
            .as_str()
            .map(str::to_string),
    }
}

pub fn set(client: NoteClient, connected: bool) -> Result<()> {
    let path = client
        .file()
        .ok_or_else(|| anyhow!("There is no settings folder"))?;
    let command = connected.then(command).transpose()?;
    let text = read(&path)?;
    if !connected && connected_command(client, &text).is_none() {
        return Ok(());
    }
    write(&path, &edit(client, &text, command.as_deref())?)
}

pub fn status() -> Result<NoteConnections> {
    let command = command()?;
    let clients = NoteClient::ALL
        .into_iter()
        .map(|client| {
            let path = client.file();
            NoteConnection {
                client,
                installed: path
                    .as_deref()
                    .and_then(Path::parent)
                    .is_some_and(Path::is_dir),
                connected: path
                    .and_then(|path| read(&path).ok())
                    .is_some_and(|text| connected_command(client, &text).is_some()),
            }
        })
        .collect();
    Ok(NoteConnections {
        clients,
        claude_code_command: format!(
            "claude mcp add --scope user {NAME} -- \"{command}\" {}",
            mcp::FLAG
        ),
        json: serde_json::to_string_pretty(&json!({
            "mcpServers": {NAME: {"command": command, "args": [mcp::FLAG]}}
        }))?,
    })
}

/// Points connected apps at where this one is now, after it was moved.
pub fn refresh() {
    let Ok(command) = command() else { return };
    for client in NoteClient::ALL {
        let Some(path) = client.file() else { continue };
        let Ok(text) = read(&path) else { continue };
        let moved = connected_command(client, &text).is_some_and(|known| known != command);
        if moved {
            if let Err(e) =
                edit(client, &text, Some(&command)).and_then(|text| write(&path, &text))
            {
                log::warn!("{client:?} still starts the old Bubblegum: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_keeps_its_other_settings_in_order() {
        let before = r#"{"zoom": 2, "mcpServers": {"other": {"command": "x"}}, "alpha": true}"#;
        let after = edit_json(before, Some("/Apps/B")).unwrap();
        assert_eq!(connected_command(NoteClient::Claude, &after).as_deref(), Some("/Apps/B"));
        let removed: Value = serde_json::from_str(&edit_json(&after, None).unwrap()).unwrap();
        assert_eq!(removed, serde_json::from_str::<Value>(before).unwrap());
        assert!(edit_json("{oops", Some("x")).is_err());
        assert!(edit_json("", Some("x")).is_ok());
    }

    #[test]
    fn chatgpt_keeps_its_comments() {
        let before = "# mine\nmodel = \"x\"\n\n[mcp_servers.other]\ncommand = \"y\"\n";
        let after = edit_toml(before, Some(r"C:\Apps\B.exe")).unwrap();
        assert!(after.starts_with(before), "{after}");
        assert_eq!(
            connected_command(NoteClient::ChatGpt, &after).as_deref(),
            Some(r"C:\Apps\B.exe")
        );
        assert_eq!(edit_toml(&after, None).unwrap().trim_end(), before.trim_end());
        assert!(edit_toml("", Some("x")).unwrap().contains("[mcp_servers.bubblegum]"));
        assert!(edit_toml("= bad", Some("x")).is_err());
    }

    #[test]
    fn writes_through_a_missing_folder() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new").join("config.toml");
        write(&path, "a = 1\n").unwrap();
        assert_eq!(read(&path).unwrap(), "a = 1\n");
        assert_eq!(read(&dir.path().join("none")).unwrap(), "");
    }
}
