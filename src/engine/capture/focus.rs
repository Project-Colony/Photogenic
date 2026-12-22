//! Which screen has the keyboard, asked from Sway and niri through their
//! sockets. Hyprland says it with its windows, see `hyprland.rs`.

use serde_json::Value;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

const LIMIT: Duration = Duration::from_millis(500);

/// The name of the connector. `None` on another desktop, or when it does not
/// answer.
pub fn screen() -> Option<String> {
    let socket = |name| std::env::var_os(name).map(PathBuf::from);
    let answer = if let Some(socket) = socket("SWAYSOCK") {
        sway(&socket)
    } else {
        niri(&socket("NIRI_SOCKET")?)
    };
    answer.unwrap_or_else(|error| {
        tracing::warn!("the desktop does not say which screen is in use: {error}");
        None
    })
}

fn connect(socket: &Path) -> io::Result<UnixStream> {
    let stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(LIMIT))?;
    stream.set_write_timeout(Some(LIMIT))?;
    Ok(stream)
}

/// The protocol of i3: a mark, the length of what follows and its kind, both
/// on four bytes in the order of the machine.
fn sway(socket: &Path) -> io::Result<Option<String>> {
    const MARK: &[u8] = b"i3-ipc";
    const GET_OUTPUTS: u32 = 3;
    let mut stream = connect(socket)?;
    let length = 0_u32.to_ne_bytes();
    stream.write_all(&[MARK, &length, &GET_OUTPUTS.to_ne_bytes()].concat())?;

    let mut header = [0; MARK.len() + 8];
    stream.read_exact(&mut header)?;
    let length = &header[MARK.len()..MARK.len() + 4];
    let length = u32::from_ne_bytes(length.try_into().map_err(io::Error::other)?);
    let mut answer = Vec::new();
    stream.take(length.into()).read_to_end(&mut answer)?;
    let screens: Vec<Value> = serde_json::from_slice(&answer)?;
    Ok(screens
        .iter()
        .find(|screen| screen["focused"] == true)
        .and_then(name_of))
}

/// One line of JSON each way.
fn niri(socket: &Path) -> io::Result<Option<String>> {
    let mut stream = connect(socket)?;
    stream.write_all(b"\"FocusedOutput\"\n")?;
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer)?;
    let answer: Value = serde_json::from_str(&answer)?;
    Ok(name_of(&answer["Ok"]["FocusedOutput"]))
}

fn name_of(screen: &Value) -> Option<String> {
    screen["name"].as_str().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::tests::Folder;
    use std::os::unix::net::UnixListener;
    use std::thread;

    /// Answers `answer` to one program that asks exactly `question`.
    fn answering(folder: &Folder, question: Vec<u8>, answer: Vec<u8>) -> PathBuf {
        let socket = folder.0.join("socket");
        let listener = UnixListener::bind(&socket).unwrap();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut asked = vec![0; question.len()];
            stream.read_exact(&mut asked).unwrap();
            assert_eq!(asked, question);
            stream.write_all(&answer).unwrap();
        });
        socket
    }

    #[test]
    fn sway_names_the_screen_in_use() {
        let folder = Folder::new("sway");
        let json =
            br#"[{"name": "DP-1", "focused": false}, {"name": "HDMI-A-1", "focused": true}]"#;
        let header = |length: usize| {
            let length = u32::try_from(length).unwrap().to_ne_bytes();
            [&b"i3-ipc"[..], &length, &3_u32.to_ne_bytes()].concat()
        };
        let answer = [&header(json.len())[..], json].concat();
        let socket = answering(&folder, header(0), answer);
        assert_eq!(sway(&socket).unwrap().as_deref(), Some("HDMI-A-1"));
        assert!(sway(&folder.0.join("missing")).is_err());
    }

    #[test]
    fn niri_names_the_screen_in_use() {
        let folder = Folder::new("niri");
        let answer = br#"{"Ok":{"FocusedOutput":{"name":"eDP-1","make":"x"}}}"#;
        let answer = [&answer[..], b"\n"].concat();
        let socket = answering(&folder, b"\"FocusedOutput\"\n".to_vec(), answer);
        assert_eq!(niri(&socket).unwrap().as_deref(), Some("eDP-1"));
    }

    #[test]
    fn a_screen_without_a_name_is_no_screen() {
        let folder = Folder::new("niri-none");
        let answer = b"{\"Ok\":{\"FocusedOutput\":null}}\n".to_vec();
        let socket = answering(&folder, b"\"FocusedOutput\"\n".to_vec(), answer);
        assert_eq!(niri(&socket).unwrap(), None);
    }
}
