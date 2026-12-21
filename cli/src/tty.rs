use std::io::{self, BufRead, Read, Write};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum KeyEvent {
    Char(char),
    Enter,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    CtrlC,
    CtrlD,
    CtrlL,
    Unknown,
}

#[derive(Debug, Default)]
pub(crate) struct LineBuffer {
    chars: Vec<char>,
    pub(crate) cursor: usize,
    history_idx: Option<usize>,
    draft: Vec<char>,
}

impl LineBuffer {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub(crate) fn as_string(&self) -> String {
        self.chars.iter().collect()
    }

    fn before_cursor_string(&self) -> String {
        self.chars[..self.cursor].iter().collect()
    }

    pub(crate) fn insert_char(&mut self, ch: char) {
        self.chars.insert(self.cursor, ch);
        self.cursor += 1;
    }

    pub(crate) fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.chars.remove(self.cursor);
        true
    }

    pub(crate) fn delete(&mut self) -> bool {
        if self.cursor >= self.chars.len() {
            return false;
        }
        self.chars.remove(self.cursor);
        true
    }

    pub(crate) fn move_left(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        true
    }

    pub(crate) fn move_right(&mut self) -> bool {
        if self.cursor >= self.chars.len() {
            return false;
        }
        self.cursor += 1;
        true
    }

    pub(crate) fn move_home(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor = 0;
        true
    }

    pub(crate) fn move_end(&mut self) -> bool {
        if self.cursor == self.chars.len() {
            return false;
        }
        self.cursor = self.chars.len();
        true
    }

    pub(crate) fn history_up(&mut self, history: &[String]) -> bool {
        if history.is_empty() {
            return false;
        }
        let next_idx = match self.history_idx {
            None => {
                self.draft = self.chars.clone();
                history.len() - 1
            }
            Some(0) => return false,
            Some(idx) => idx - 1,
        };
        self.history_idx = Some(next_idx);
        self.chars = history[next_idx].chars().collect();
        self.cursor = self.chars.len();
        true
    }

    pub(crate) fn history_down(&mut self, history: &[String]) -> bool {
        let Some(curr) = self.history_idx else {
            return false;
        };
        if curr + 1 < history.len() {
            let next_idx = curr + 1;
            self.history_idx = Some(next_idx);
            self.chars = history[next_idx].chars().collect();
        } else {
            self.history_idx = None;
            self.chars = std::mem::take(&mut self.draft);
        }
        self.cursor = self.chars.len();
        true
    }
}

pub(crate) enum ReadLineOutcome {
    Line(String),
    Interrupted,
    Eof,
}

fn decode_csi_sequence(params: &[u8], final_byte: u8) -> KeyEvent {
    match final_byte {
        b'A' => KeyEvent::Up,
        b'B' => KeyEvent::Down,
        b'C' => KeyEvent::Right,
        b'D' => KeyEvent::Left,
        b'H' => KeyEvent::Home,
        b'F' => KeyEvent::End,
        b'~' => match params {
            b"1" | b"7" => KeyEvent::Home,
            b"3" => KeyEvent::Delete,
            b"4" | b"8" => KeyEvent::End,
            _ => KeyEvent::Unknown,
        },
        _ => KeyEvent::Unknown,
    }
}

fn read_single_byte(reader: &mut impl Read) -> io::Result<Option<u8>> {
    let mut byte = [0u8; 1];
    loop {
        match reader.read(&mut byte) {
            Ok(0) => return Ok(None),
            Ok(_) => return Ok(Some(byte[0])),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
}

pub(crate) fn read_key_event(reader: &mut impl Read) -> io::Result<Option<KeyEvent>> {
    let Some(b) = read_single_byte(reader)? else {
        return Ok(None);
    };

    let ev = match b {
        0x01 => KeyEvent::Home,
        0x03 => KeyEvent::CtrlC,
        0x04 => KeyEvent::CtrlD,
        0x05 => KeyEvent::End,
        0x0C => KeyEvent::CtrlL,
        b'\r' | b'\n' => KeyEvent::Enter,
        0x7F | 0x08 => KeyEvent::Backspace,
        0x1B => {
            let Some(next) = read_single_byte(reader)? else {
                return Ok(None);
            };
            match next {
                b'[' => {
                    let mut params = Vec::new();
                    loop {
                        let Some(c) = read_single_byte(reader)? else {
                            return Ok(None);
                        };
                        if (0x30..=0x3F).contains(&c) {
                            if params.len() < 16 {
                                params.push(c);
                            }
                        } else if (0x20..=0x2F).contains(&c) {
                            // Intermediate CSI bytes; keep scanning for final byte.
                        } else {
                            break decode_csi_sequence(&params, c);
                        }
                    }
                }
                b'O' => {
                    let Some(c) = read_single_byte(reader)? else {
                        return Ok(None);
                    };
                    match c {
                        b'A' => KeyEvent::Up,
                        b'B' => KeyEvent::Down,
                        b'C' => KeyEvent::Right,
                        b'D' => KeyEvent::Left,
                        b'H' => KeyEvent::Home,
                        b'F' => KeyEvent::End,
                        _ => KeyEvent::Unknown,
                    }
                }
                _ => KeyEvent::Unknown,
            }
        }
        0x20..=0x7E => KeyEvent::Char(b as char),
        0x80..=0xFF => {
            let width = if (b & 0xE0) == 0xC0 {
                2
            } else if (b & 0xF0) == 0xE0 {
                3
            } else if (b & 0xF8) == 0xF0 {
                4
            } else {
                return Ok(Some(KeyEvent::Unknown));
            };
            let mut utf8 = [0u8; 4];
            utf8[0] = b;
            for slot in &mut utf8[1..width] {
                let Some(cont) = read_single_byte(reader)? else {
                    return Ok(None);
                };
                *slot = cont;
            }
            match std::str::from_utf8(&utf8[..width]) {
                Ok(s) => s
                    .chars()
                    .next()
                    .map(KeyEvent::Char)
                    .unwrap_or(KeyEvent::Unknown),
                Err(_) => KeyEvent::Unknown,
            }
        }
        _ => KeyEvent::Unknown,
    };

    Ok(Some(ev))
}

fn redraw_line(out: &mut impl Write, prompt: &str, buf: &LineBuffer) -> io::Result<()> {
    let full = buf.as_string();
    write!(out, "\r{prompt}{full}\x1B[K")?;
    if buf.cursor < buf.chars.len() {
        let prefix = buf.before_cursor_string();
        write!(out, "\r{prompt}{prefix}")?;
    }
    out.flush()
}

#[cfg(target_os = "linux")]
mod raw_term {
    use std::io;
    use std::os::fd::AsRawFd;

    const TCSANOW: i32 = 0;
    const ISIG: u32 = 0o000_001;
    const ICANON: u32 = 0o000_002;
    const ECHO: u32 = 0o000_010;
    const IEXTEN: u32 = 0o100_000;
    const ICRNL: u32 = 0o000_400;
    const IXON: u32 = 0o002_000;
    const VTIME: usize = 5;
    const VMIN: usize = 6;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Termios {
        c_iflag: u32,
        c_oflag: u32,
        c_cflag: u32,
        c_lflag: u32,
        c_line: u8,
        c_cc: [u8; 32],
        c_ispeed: u32,
        c_ospeed: u32,
    }

    impl Termios {
        fn zeroed() -> Self {
            Self {
                c_iflag: 0,
                c_oflag: 0,
                c_cflag: 0,
                c_lflag: 0,
                c_line: 0,
                c_cc: [0; 32],
                c_ispeed: 0,
                c_ospeed: 0,
            }
        }
    }

    unsafe extern "C" {
        fn tcgetattr(fd: i32, termios_p: *mut Termios) -> i32;
        fn tcsetattr(fd: i32, optional_actions: i32, termios_p: *const Termios) -> i32;
    }

    pub(super) struct RawModeGuard {
        fd: i32,
        original: Termios,
    }

    impl RawModeGuard {
        pub(super) fn enter(stdin: &io::Stdin) -> io::Result<Self> {
            let fd = stdin.as_raw_fd();
            let mut original = Termios::zeroed();
            // SAFETY: `original` points to valid initialized `Termios` memory matching Linux ABI.
            let rc = unsafe { tcgetattr(fd, &mut original) };
            if rc != 0 {
                return Err(io::Error::last_os_error());
            }

            let mut raw = original;
            raw.c_iflag &= !(ICRNL | IXON);
            raw.c_lflag &= !(ICANON | ECHO | ISIG | IEXTEN);
            raw.c_cc[VMIN] = 1;
            raw.c_cc[VTIME] = 0;

            // SAFETY: `raw` is a valid `Termios` derived from `tcgetattr`.
            let rc = unsafe { tcsetattr(fd, TCSANOW, &raw) };
            if rc != 0 {
                return Err(io::Error::last_os_error());
            }

            Ok(Self { fd, original })
        }
    }

    impl Drop for RawModeGuard {
        fn drop(&mut self) {
            // SAFETY: Restores the original `Termios` captured on `RawModeGuard::enter`.
            unsafe {
                tcsetattr(self.fd, TCSANOW, &self.original);
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn read_interactive_line(
    stdin: &io::Stdin,
    stdout: &mut io::Stdout,
    prompt: &str,
    history: &[String],
) -> io::Result<ReadLineOutcome> {
    let Ok(_guard) = raw_term::RawModeGuard::enter(stdin) else {
        return read_fallback_line(stdin, stdout, prompt);
    };

    let mut lock = stdin.lock();
    let mut out = stdout.lock();
    write!(out, "{prompt}")?;
    out.flush()?;

    let mut buf = LineBuffer::new();

    loop {
        let Some(key) = read_key_event(&mut lock)? else {
            writeln!(out)?;
            out.flush()?;
            return Ok(ReadLineOutcome::Eof);
        };

        match key {
            KeyEvent::Char(ch) => {
                buf.insert_char(ch);
                redraw_line(&mut out, prompt, &buf)?;
            }
            KeyEvent::Backspace => {
                if buf.backspace() {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::Delete => {
                if buf.delete() {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::Left => {
                if buf.move_left() {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::Right => {
                if buf.move_right() {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::Home => {
                if buf.move_home() {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::End => {
                if buf.move_end() {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::Up => {
                if buf.history_up(history) {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::Down => {
                if buf.history_down(history) {
                    redraw_line(&mut out, prompt, &buf)?;
                }
            }
            KeyEvent::CtrlL => {
                write!(out, "\x1B[2J\x1B[H")?;
                redraw_line(&mut out, prompt, &buf)?;
            }
            KeyEvent::CtrlC => {
                writeln!(out, "^C")?;
                out.flush()?;
                return Ok(ReadLineOutcome::Interrupted);
            }
            KeyEvent::CtrlD => {
                if buf.is_empty() {
                    writeln!(out)?;
                    out.flush()?;
                    return Ok(ReadLineOutcome::Eof);
                }
            }
            KeyEvent::Enter => {
                writeln!(out)?;
                out.flush()?;
                return Ok(ReadLineOutcome::Line(buf.as_string()));
            }
            KeyEvent::Unknown => {}
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn read_interactive_line(
    stdin: &io::Stdin,
    stdout: &mut io::Stdout,
    prompt: &str,
    _history: &[String],
) -> io::Result<ReadLineOutcome> {
    read_fallback_line(stdin, stdout, prompt)
}

pub(crate) fn read_fallback_line(
    stdin: &io::Stdin,
    stdout: &mut io::Stdout,
    prompt: &str,
) -> io::Result<ReadLineOutcome> {
    {
        let mut out = stdout.lock();
        write!(out, "{prompt}")?;
        out.flush()?;
    }

    let mut line = String::new();
    match stdin.lock().read_line(&mut line)? {
        0 => Ok(ReadLineOutcome::Eof),
        _ => Ok(ReadLineOutcome::Line(line)),
    }
}
