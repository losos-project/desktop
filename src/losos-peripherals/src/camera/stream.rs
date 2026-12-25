//! What a camera machine sends while an app uses its camera.

use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

/// How long the first frame may take: the machine starts ffmpeg for it, and
/// the camera itself. Asking again sooner finds the camera still taken by
/// the ffmpeg before, so a slow machine would never show anything.
const FIRST: Duration = Duration::from_secs(60);
/// How long the next bytes may take once there are some. A machine that
/// stops sending is gone, or its camera is.
const NEXT: Duration = Duration::from_secs(5);
/// How long `next` waits before the caller may look whether an app still
/// uses the camera.
const LOOK: Duration = Duration::from_millis(500);

/// One request to a camera machine through its socket.
pub(super) fn ask(socket: &Path, request: &str) -> io::Result<UnixStream> {
    let mut conn = UnixStream::connect(socket)?;
    conn.write_all(format!("{request}\n").as_bytes())?;
    conn.set_read_timeout(Some(NEXT))?;
    Ok(conn)
}

/// The frames of a camera that is on, until this is dropped.
pub(super) struct Stream {
    conn: BufReader<UnixStream>,
    until: Instant,
}

impl Stream {
    /// Turns the camera on in its machine.
    pub(super) fn start(socket: &Path) -> io::Result<Self> {
        ask(socket, super::STREAM).map(Self::new)
    }

    fn new(conn: UnixStream) -> Self {
        Self {
            conn: BufReader::new(conn),
            until: Instant::now() + FIRST,
        }
    }

    /// Reads the next frame into `frame`, or says that none has come yet.
    pub(super) fn next(&mut self, frame: &mut [u8]) -> io::Result<bool> {
        self.conn.get_ref().set_read_timeout(Some(LOOK))?;
        match self.conn.fill_buf() {
            Ok(_) => {}
            Err(e) if waiting(&e) && Instant::now() < self.until => return Ok(false),
            Err(e) => return Err(e),
        }
        self.conn.get_ref().set_read_timeout(Some(NEXT))?;
        self.conn.read_exact(frame)?;
        self.until = Instant::now() + NEXT;
        Ok(true)
    }
}

/// Whether a read ended only because nothing came in time.
fn waiting(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_first_frame_is_waited_for() {
        let (host, mut machine) = UnixStream::pair().unwrap();
        let mut stream = Stream::new(host);
        let mut frame = [0; 4];
        assert!(!stream.next(&mut frame).unwrap());
        machine.write_all(b"onetwo").unwrap();
        assert!(stream.next(&mut frame).unwrap());
        assert_eq!(&frame, b"onet");
        // The start of the next frame is not lost with the one before.
        machine.write_all(b"wo").unwrap();
        assert!(stream.next(&mut frame).unwrap());
        assert_eq!(&frame, b"wowo");
    }

    #[test]
    fn a_silent_machine_and_one_that_hangs_up_end_the_stream() {
        let (host, machine) = UnixStream::pair().unwrap();
        let mut stream = Stream::new(host);
        let mut frame = [0; 4];
        stream.until = Instant::now();
        assert!(waiting(&stream.next(&mut frame).unwrap_err()));
        drop(machine);
        let ended = stream.next(&mut frame).unwrap_err();
        assert_eq!(ended.kind(), ErrorKind::UnexpectedEof);
    }
}
