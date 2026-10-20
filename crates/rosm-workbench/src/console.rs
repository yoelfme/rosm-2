//! The console session of the Terminal tab (#100): the key encoding.
//! No GPUI in this module; it is tested without a window.

/// Translate one key press into the bytes a terminal sends, following the
/// xterm control sequences reference. `key` is the GPUI key name ("a",
/// "enter", "left"), `key_char` the printable text of the press when there
/// is one. `app_cursor` selects the SS3 form of the cursor keys that
/// full-screen programs request (DECCKM). Returns `None` for a key with no
/// sequence, which the window then leaves alone.
pub fn encode_key(
    key: &str,
    key_char: Option<&str>,
    control: bool,
    alt: bool,
    app_cursor: bool,
) -> Option<Vec<u8>> {
    let cursor = |letter: u8| -> Vec<u8> {
        // CSI A-D normally, SS3 A-D in application cursor mode.
        if app_cursor {
            vec![0x1b, b'O', letter]
        } else {
            vec![0x1b, b'[', letter]
        }
    };
    let mut bytes = match key {
        "enter" => vec![b'\r'],
        // Backspace sends DEL, the xterm default (backarrowKey false).
        "backspace" => vec![0x7f],
        "delete" => b"\x1b[3~".to_vec(),
        "tab" => vec![b'\t'],
        "escape" => vec![0x1b],
        "up" => cursor(b'A'),
        "down" => cursor(b'B'),
        "right" => cursor(b'C'),
        "left" => cursor(b'D'),
        "home" => b"\x1b[H".to_vec(),
        "end" => b"\x1b[F".to_vec(),
        "pageup" => b"\x1b[5~".to_vec(),
        "pagedown" => b"\x1b[6~".to_vec(),
        "space" if control => vec![0],
        _ if control => {
            // The C0 controls: the letter with bits 6 and 7 cleared, and the
            // five punctuation controls ESC, FS, GS, RS and US.
            let c = key.chars().next()?;
            match c.to_ascii_lowercase() {
                'a'..='z' => vec![(c.to_ascii_lowercase() as u8) & 0x1f],
                '[' => vec![0x1b],
                '\\' => vec![0x1c],
                ']' => vec![0x1d],
                '^' => vec![0x1e],
                '_' => vec![0x1f],
                _ => return None,
            }
        }
        _ => {
            let text = key_char?;
            if text.is_empty() {
                return None;
            }
            text.as_bytes().to_vec()
        }
    };
    if alt {
        // Alt as meta: ESC before the key's own bytes (eightBitInput false).
        bytes.insert(0, 0x1b);
    }
    Some(bytes)
}
