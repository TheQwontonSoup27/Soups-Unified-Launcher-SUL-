//! Windows' own way to ask a place on the internet (WinHTTP), Windows only. It speaks TLS with the certificates that Windows trusts,
//! goes through the proxy that is set in Windows, and Windows' updates keep it safe.

use std::ffi::c_void;
use std::io;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use zeroize::Zeroizing;

use crate::ask::{Answer, How, Internet, NoAnswer, Question};
use crate::place::Place;

#[link(name = "winhttp")]
unsafe extern "system" {
    fn WinHttpOpen(
        agent: *const u16,
        access: u32,
        proxy: *const u16,
        around_it: *const u16,
        flags: u32,
    ) -> *mut c_void;
    fn WinHttpSetTimeouts(
        handle: *mut c_void,
        find: i32,
        connect: i32,
        send: i32,
        receive: i32,
    ) -> i32;
    fn WinHttpSetOption(handle: *mut c_void, option: u32, value: *const c_void, size: u32) -> i32;
    fn WinHttpConnect(
        session: *mut c_void,
        host: *const u16,
        port: u16,
        reserved: u32,
    ) -> *mut c_void;
    fn WinHttpOpenRequest(
        connection: *mut c_void,
        verb: *const u16,
        path: *const u16,
        version: *const u16,
        from: *const u16,
        accept: *const *const u16,
        flags: u32,
    ) -> *mut c_void;
    fn WinHttpSendRequest(
        request: *mut c_void,
        headers: *const u16,
        headers_length: u32,
        text: *const c_void,
        text_length: u32,
        total_length: u32,
        context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(request: *mut c_void, reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        request: *mut c_void,
        what: u32,
        name: *const u16,
        value: *mut c_void,
        size: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpQueryDataAvailable(request: *mut c_void, bytes: *mut u32) -> i32;
    fn WinHttpReadData(request: *mut c_void, into: *mut c_void, room: u32, read: *mut u32) -> i32;
    fn WinHttpCloseHandle(handle: *mut c_void) -> i32;
}

/// The proxy that is set in Windows, if there is one.
const ACCESS_AS_WINDOWS: u32 = 4;
const FLAG_SECURE: u32 = 0x0080_0000;
const OPTION_DISABLE: u32 = 63;
/// Cookies, going on to another address, and answering who the person is.
const COOKIES_REDIRECTS_LOGINS: u32 = 1 | 2 | 4;
const OPTION_PROTOCOLS: u32 = 84;
/// How long Windows waits for the beginning of an answer, with all its headers.
const OPTION_BEGINNING: u32 = 7;
const TLS_1_2: u32 = 0x0800;
const TLS_1_3: u32 = 0x2000;
const QUERY_STATUS: u32 = 19;
const QUERY_LENGTH: u32 = 5;
const AS_NUMBER: u32 = 0x2000_0000;

/// How long SUL waits.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Patience {
    /// For the place to be found, and for it to take the question.
    pub reach: Duration,
    /// For the answer to begin, and then for each piece of it.
    pub piece: Duration,
    /// For all of it.
    pub all: Duration,
}

/// Something that Windows opened for SUL.
struct Handle(*mut c_void);

// SAFETY: WinHTTP's handles can be used from any thread. SUL shares only the session, which is made for that.
unsafe impl Send for Handle {}
// SAFETY: as above.
unsafe impl Sync for Handle {}

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, u32> {
        if raw.is_null() {
            Err(last_error())
        } else {
            Ok(Self(raw))
        }
    }

    fn set(&self, option: u32, value: u32) -> Result<(), u32> {
        // SAFETY: the handle is open, and Windows copies the four bytes of `value` during the call.
        done(unsafe { WinHttpSetOption(self.0, option, (&raw const value).cast(), 4) })
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: Windows gave this handle to SUL, and nothing uses it any more.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn last_error() -> u32 {
    io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32
}

fn done(worked: i32) -> Result<(), u32> {
    if worked == 0 {
        Err(last_error())
    } else {
        Ok(())
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// IGDB itself gives up on a question after 27 seconds.
pub(crate) const PATIENCE: Patience = Patience {
    reach: Duration::from_secs(15),
    piece: Duration::from_secs(30),
    all: Duration::from_secs(90),
};

pub(crate) struct WindowsClient {
    patience: Patience,
    /// Opened with the first question, so that it costs nothing before.
    session: OnceLock<Result<Handle, u32>>,
}

impl WindowsClient {
    pub fn new(patience: Patience) -> Self {
        Self {
            patience,
            session: OnceLock::new(),
        }
    }

    fn open(&self) -> Result<Handle, u32> {
        let agent = wide("SUL");
        // SAFETY: the name ends with a zero and outlives the call; the other two texts may be missing.
        let session = Handle::new(unsafe {
            WinHttpOpen(agent.as_ptr(), ACCESS_AS_WINDOWS, null(), null(), 0)
        })?;
        // An older Windows does not know TLS 1.3. Anything below 1.2 is never used.
        session
            .set(OPTION_PROTOCOLS, TLS_1_2 | TLS_1_3)
            .or_else(|_| session.set(OPTION_PROTOCOLS, TLS_1_2))?;
        // For Windows, no time at all means for ever.
        let [reach, piece] = [self.patience.reach, self.patience.piece]
            .map(|t| t.as_millis().clamp(1, 600_000) as i32);
        // SAFETY: the handle is open.
        done(unsafe { WinHttpSetTimeouts(session.0, reach, reach, piece, piece) })?;
        session.set(OPTION_BEGINNING, piece as u32)?;
        Ok(session)
    }

    /// `port` and `safe` are for the tests, which ask a made-up place on this PC. The places themselves are only asked the safe way.
    fn send(
        &self,
        host: &str,
        port: u16,
        safe: bool,
        question: &Question<'_>,
    ) -> Result<Answer, NoAnswer> {
        if !question.is_proper() {
            return Err(NoAnswer::NotAsked(question.to));
        }
        let session = self.session.get_or_init(|| self.open());
        let session = session.as_ref().map_err(|code| why(question.to, *code))?;
        let start = Instant::now();
        let said = self::ask(session, host, port, safe, question)
            .map_err(|code| why(question.to, code))
            .and_then(|request| read(&request, question, start + self.patience.all));
        match said {
            // Windows, or a proxy on the way, may give another number for a wait that was too long.
            Err(NoAnswer::Failed { place, .. }) if start.elapsed() >= self.patience.piece => {
                Err(NoAnswer::TooSlow(place))
            }
            said => said,
        }
    }
}

impl Internet for WindowsClient {
    fn ask(&self, question: &Question<'_>) -> Result<Answer, NoAnswer> {
        self.send(question.to.host(), 443, true, question)
    }
}

/// Send the question, and wait until the answer begins.
fn ask(
    session: &Handle,
    host: &str,
    port: u16,
    safe: bool,
    question: &Question<'_>,
) -> Result<Request, u32> {
    let (verb, text) = match question.how {
        How::Get => ("GET", ""),
        How::Post(text) => ("POST", text),
    };
    let [host, verb, path] = [host, verb, question.path].map(wide);
    // The owner's pass can be in them, so they are wiped afterwards.
    let mut headers = Zeroizing::new(Vec::new());
    for (name, value) in question.headers {
        for part in [name, ": ", value, "\r\n"] {
            headers.extend(part.encode_utf16());
        }
    }
    let flags = if safe { FLAG_SECURE } else { 0 };

    // SAFETY: the session is open, and the name ends with a zero and outlives the call.
    let connection = Handle::new(unsafe { WinHttpConnect(session.0, host.as_ptr(), port, 0) })?;
    // SAFETY: the connection is open, both texts end with a zero and outlive the call, and the other three may be missing.
    let request = Handle::new(unsafe {
        WinHttpOpenRequest(
            connection.0,
            verb.as_ptr(),
            path.as_ptr(),
            null(),
            null(),
            null(),
            flags,
        )
    })?;
    request.set(OPTION_DISABLE, COOKIES_REDIRECTS_LOGINS)?;
    let start = if headers.is_empty() {
        null()
    } else {
        headers.as_ptr()
    };
    // SAFETY: the request is open. Both texts are as long as it says, and they outlive the request's use of them, because nothing is
    // sent any more once the answer begins, which the next call waits for.
    done(unsafe {
        WinHttpSendRequest(
            request.0,
            start,
            headers.len() as u32,
            text.as_ptr().cast(),
            text.len() as u32,
            text.len() as u32,
            0,
        )
    })?;
    // SAFETY: the request is open and was sent.
    done(unsafe { WinHttpReceiveResponse(request.0, null_mut()) })?;
    Ok(Request {
        request,
        _connection: connection,
    })
}

/// A question that was sent, and whose answer has begun. It is closed before its connection.
struct Request {
    request: Handle,
    _connection: Handle,
}

impl Request {
    /// A header that is a number.
    fn number(&self, what: u32) -> Option<u32> {
        let (mut value, mut size) = (0_u32, 4_u32);
        // SAFETY: the request is open and its answer has begun. `value` has room for the four bytes that `size` says.
        let found = unsafe {
            WinHttpQueryHeaders(
                self.request.0,
                what | AS_NUMBER,
                null(),
                (&raw mut value).cast(),
                &mut size,
                null_mut(),
            )
        };
        (found != 0).then_some(value)
    }

    /// The next piece of the answer, added to `body`. No more came when it is as long as before.
    fn piece(&self, body: &mut Vec<u8>, most: usize) -> Result<Piece, u32> {
        let (mut waiting, mut read) = (0, 0);
        // SAFETY: the request is open, and `waiting` outlives the call.
        done(unsafe { WinHttpQueryDataAvailable(self.request.0, &mut waiting) })?;
        if waiting == 0 {
            return Ok(Piece::Last);
        }
        let before = body.len();
        if before + waiting as usize > most {
            return Ok(Piece::TooMuch);
        }
        body.resize(before + waiting as usize, 0);
        // SAFETY: the request is open, and `body` has `waiting` bytes from `before` on.
        done(unsafe {
            WinHttpReadData(
                self.request.0,
                body[before..].as_mut_ptr().cast(),
                waiting,
                &mut read,
            )
        })?;
        body.truncate(before + read as usize);
        Ok(if read == 0 { Piece::Last } else { Piece::More })
    }
}

enum Piece {
    More,
    Last,
    TooMuch,
}

fn read(request: &Request, question: &Question<'_>, until: Instant) -> Result<Answer, NoAnswer> {
    let failed = |code| why(question.to, code);
    let status = request
        .number(QUERY_STATUS)
        .ok_or_else(|| failed(last_error()))?;
    let length = request.number(QUERY_LENGTH);
    let mut body = Vec::new();
    loop {
        if Instant::now() > until {
            return Err(NoAnswer::TooSlow(question.to));
        }
        match request.piece(&mut body, question.most).map_err(failed)? {
            Piece::More => {}
            Piece::TooMuch => return Err(NoAnswer::TooMuch(question.to)),
            Piece::Last => break,
        }
    }
    if length.is_some_and(|length| length as usize != body.len()) {
        return Err(failed(BROKEN_OFF));
    }
    Ok(Answer {
        status: u16::try_from(status).unwrap_or(0),
        body,
    })
}

const BROKEN_OFF: u32 = 12030;

/// What one of WinHTTP's numbers means for the person.
fn why(place: Place, code: u32) -> NoAnswer {
    match code {
        12002 => NoAnswer::TooSlow(place),
        // The name is not known, or nobody is there.
        12007 | 12029 => NoAnswer::NotReached(place),
        // Everything that can be wrong with a certificate.
        12037 | 12038 | 12044 | 12045 | 12057 | 12157 | 12169 | 12170 | 12175 | 12179 => {
            NoAnswer::NotSafe(place)
        }
        code => NoAnswer::Failed { place, code },
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::thread::{JoinHandle, sleep, spawn};

    use super::*;

    /// A made-up place on this PC. It takes one question after the other, writes each down and gives the answer that is next.
    struct MadeUpPlace {
        port: u16,
        heard: JoinHandle<Vec<String>>,
    }

    impl MadeUpPlace {
        fn new(answers: impl IntoIterator<Item = Vec<u8>> + Send + 'static) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let answers: Vec<Vec<u8>> = answers.into_iter().collect();
            let heard = spawn(move || {
                let mut heard = Vec::new();
                for answer in answers {
                    let (mut talk, _) = listener.accept().unwrap();
                    heard.push(question_in(&mut talk));
                    // The other side may hang up before it has everything.
                    let _ = talk.write_all(&answer);
                }
                heard
            });
            Self { port, heard }
        }

        fn ask(&self, client: &WindowsClient, question: &Question<'_>) -> Result<Answer, NoAnswer> {
            client.send("127.0.0.1", self.port, false, question)
        }

        fn heard(self) -> Vec<String> {
            self.heard.join().unwrap()
        }
    }

    /// Everything up to the end of the question, with its own text.
    fn question_in(talk: &mut TcpStream) -> String {
        let mut text = Vec::new();
        let mut piece = [0; 4096];
        loop {
            let read = talk.read(&mut piece).unwrap();
            assert!(read > 0, "it hung up: {}", String::from_utf8_lossy(&text));
            text.extend_from_slice(&piece[..read]);
            let so_far = String::from_utf8_lossy(&text).into_owned();
            if let Some((head, body)) = so_far.split_once("\r\n\r\n") {
                let length = head
                    .lines()
                    .filter_map(|line| line.split_once(':'))
                    .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                    .map_or(0, |(_, value)| value.trim().parse().unwrap());
                if body.len() >= length {
                    return so_far;
                }
            }
        }
    }

    fn answer(status: &str, headers: &str, body: &str) -> Vec<u8> {
        format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n{body}",
            body.len()
        )
        .into_bytes()
    }

    fn question(most: usize) -> Question<'static> {
        Question {
            to: Place::Igdb,
            path: "/v4/games",
            how: How::Get,
            headers: &[],
            most,
        }
    }

    #[test]
    fn it_says_what_it_was_told_and_nothing_about_the_pc() {
        let place = MadeUpPlace::new([answer("200 OK", "", "[]")]);
        let client = WindowsClient::new(PATIENCE);
        let said = place.ask(
            &client,
            &Question {
                how: How::Post("fields name; where name = \"Zoë\";"),
                headers: &[("Client-ID", "abc"), ("Authorization", "Bearer def")],
                ..question(100)
            },
        );
        assert_eq!(
            said.unwrap(),
            Answer {
                status: 200,
                body: b"[]".to_vec()
            }
        );
        let heard = place.heard().remove(0);
        let (head, body) = heard.split_once("\r\n\r\n").unwrap();
        assert_eq!(body, "fields name; where name = \"Zoë\";");
        let mut lines = head.lines();
        assert_eq!(lines.next(), Some("POST /v4/games HTTP/1.1"));
        let mut headers: Vec<(String, &str)> = lines
            .map(|line| line.split_once(':').unwrap())
            .map(|(name, value)| (name.to_ascii_lowercase(), value.trim()))
            .collect();
        headers.sort();
        let names: Vec<&str> = headers.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                "authorization",
                "client-id",
                "connection",
                "content-length",
                "host",
                "user-agent"
            ],
            "{headers:?}"
        );
        let value = |name: &str| headers.iter().find(|(n, _)| n == name).unwrap().1;
        assert_eq!(value("authorization"), "Bearer def");
        assert_eq!(value("client-id"), "abc");
        assert_eq!(value("user-agent"), "SUL");
    }

    #[test]
    fn it_hands_on_what_the_place_says_also_when_that_is_no() {
        let client = WindowsClient::new(PATIENCE);
        for (line, status) in [
            ("200 OK", 200),
            ("400 Bad Request", 400),
            ("401 Unauthorized", 401),
            ("404 Not Found", 404),
            ("429 Too Many Requests", 429),
            ("503 Service Unavailable", 503),
        ] {
            let place = MadeUpPlace::new([answer(line, "", "why")]);
            let said = place.ask(&client, &question(100)).unwrap();
            assert_eq!((said.status, said.body.as_slice()), (status, &b"why"[..]));
            assert!(place.heard()[0].starts_with("GET /v4/games HTTP/1.1\r\n"));
        }
    }

    #[test]
    fn it_never_follows_to_another_place() {
        let place = MadeUpPlace::new([answer(
            "302 Found",
            "Location: http://127.0.0.1:9/elsewhere\r\n",
            "",
        )]);
        let client = WindowsClient::new(PATIENCE);
        assert_eq!(place.ask(&client, &question(100)).unwrap().status, 302);
    }

    #[test]
    fn it_keeps_nothing_that_a_place_wants_to_know_it_by() {
        let place = MadeUpPlace::new([
            answer("200 OK", "Set-Cookie: who=you; Max-Age=9999\r\n", "1"),
            answer("200 OK", "", "2"),
        ]);
        let client = WindowsClient::new(PATIENCE);
        for _ in 0..2 {
            place.ask(&client, &question(100)).unwrap();
        }
        for heard in place.heard() {
            assert!(!heard.to_ascii_lowercase().contains("cookie"), "{heard}");
        }
    }

    #[test]
    fn it_does_not_tell_its_windows_name_to_a_place_that_asks_for_a_password() {
        let ask_who = "WWW-Authenticate: NTLM\r\nWWW-Authenticate: Negotiate\r\n";
        let place = MadeUpPlace::new([answer("401 Unauthorized", ask_who, "who are you")]);
        let client = WindowsClient::new(PATIENCE);
        assert_eq!(place.ask(&client, &question(100)).unwrap().status, 401);
        assert!(!place.heard()[0].contains("Authorization"));
    }

    #[test]
    fn a_long_answer_comes_whole_and_one_that_is_too_long_not_at_all() {
        let long = "x".repeat(200_000);
        let pieces = {
            let mut text =
                "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
                    .to_owned();
            for piece in long.as_bytes().chunks(7_001) {
                text += &format!("{:x}\r\n{}\r\n", piece.len(), "x".repeat(piece.len()));
            }
            (text + "0\r\n\r\n").into_bytes()
        };
        for way in [answer("200 OK", "", &long), pieces] {
            let client = WindowsClient::new(PATIENCE);
            let place = MadeUpPlace::new([way.clone(), way]);
            let said = place.ask(&client, &question(long.len())).unwrap();
            assert_eq!(said.body.len(), long.len());
            assert_eq!(
                place.ask(&client, &question(long.len() - 1)),
                Err(NoAnswer::TooMuch(Place::Igdb))
            );
        }
    }

    #[test]
    fn half_an_answer_is_none() {
        let mut half = answer("200 OK", "", "[1, 2, 3]");
        half.truncate(half.len() - 4);
        let place = MadeUpPlace::new([half]);
        let client = WindowsClient::new(PATIENCE);
        let said = place.ask(&client, &question(100));
        assert!(said.is_err(), "{said:?}");
    }

    /// A place that takes every question and never says a word: its port, and how often it was asked. It stays for as long as the
    /// tests run, so only the one who asks can put an end to the wait.
    fn silent_place() -> (u16, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&asked);
        spawn(move || {
            let mut talks = Vec::new();
            for talk in listener.incoming() {
                let mut talk = talk.unwrap();
                question_in(&mut talk);
                count.fetch_add(1, Ordering::Relaxed);
                talks.push(talk);
            }
        });
        (port, asked)
    }

    /// What `work` gives and how long it took, or nothing if that is longer than a minute.
    fn timed<T: Send + 'static>(
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Option<(T, Duration)> {
        let (done, waiting) = mpsc::channel();
        spawn(move || {
            let start = Instant::now();
            let said = work();
            let _ = done.send((said, start.elapsed()));
        });
        waiting.recv_timeout(Duration::from_secs(60)).ok()
    }

    #[test]
    fn it_does_not_wait_for_ever() {
        let (port, asked) = silent_place();
        let (said, waited) = timed(move || {
            let client = WindowsClient::new(Patience {
                piece: Duration::from_millis(700),
                ..PATIENCE
            });
            client.send("127.0.0.1", port, false, &question(100))
        })
        .expect("it waits for ever");
        assert_eq!(said, Err(NoAnswer::TooSlow(Place::Igdb)));
        let asked = asked.load(Ordering::Relaxed);
        assert!(waited < Duration::from_secs(20), "{waited:?}, {asked}");
    }

    /// Only for one run on GitHub's Windows: how long does Windows itself take?
    #[test]
    fn how_long_windows_takes() {
        type Told = Option<(Result<(), u32>, Duration)>;
        let mut told: Vec<(String, JoinHandle<(Told, usize)>)> = Vec::new();
        for millis in [700, 2_000, 5_000] {
            for beginning in [true, false] {
                let name = format!("silent, {millis} ms a piece, beginning set: {beginning}");
                told.push((
                    name,
                    spawn(move || {
                        let (port, asked) = silent_place();
                        let took = timed(move || {
                            let client = WindowsClient::new(Patience {
                                piece: Duration::from_millis(millis),
                                ..PATIENCE
                            });
                            let session = client.open().unwrap();
                            if !beginning {
                                session.set(OPTION_BEGINNING, 90_000).unwrap();
                            }
                            ask(&session, "127.0.0.1", port, false, &question(100)).map(|_| ())
                        });
                        (took, asked.load(Ordering::Relaxed))
                    }),
                ));
            }
        }
        for (name, host, port) in [
            ("nobody there", "127.0.0.1", 9),
            ("no such name", "no-such-place.invalid", 80),
        ] {
            told.push((
                name.to_owned(),
                spawn(move || {
                    let took = timed(move || {
                        let session = WindowsClient::new(PATIENCE).open().unwrap();
                        ask(&session, host, port, false, &question(100)).map(|_| ())
                    });
                    (took, 0)
                }),
            ));
        }
        for access in [ACCESS_AS_WINDOWS, 1] {
            told.push((
                format!("three answers, access {access}"),
                spawn(move || {
                    let client = WindowsClient::new(PATIENCE);
                    let agent = wide("SUL");
                    // SAFETY: as in `open`.
                    let session = Handle::new(unsafe {
                        WinHttpOpen(agent.as_ptr(), access, null(), null(), 0)
                    });
                    assert!(client.session.set(session).is_ok());
                    let answers = [(); 3].map(|()| answer("200 OK", "", "[]"));
                    let place = MadeUpPlace::new(answers);
                    let start = Instant::now();
                    let took = [(); 3].map(|()| {
                        place.ask(&client, &question(100)).unwrap();
                        start.elapsed()
                    });
                    let _ = writeln!(std::io::stderr(), "MEASURED access {access}: {took:?}");
                    (None, 3)
                }),
            ));
        }
        for (name, one) in told {
            let (took, asked) = one.join().unwrap();
            // Written past the test's own keeping of its words, so that the log has it.
            let _ = writeln!(
                std::io::stderr(),
                "MEASURED {name}: {took:?}, asked {asked}"
            );
        }
    }

    #[test]
    fn it_does_not_let_a_place_drag_an_answer_out() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let slow = spawn(move || {
            let (mut talk, _) = listener.accept().unwrap();
            question_in(&mut talk);
            let _ = talk.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\n");
            for _ in 0..40 {
                sleep(Duration::from_millis(100));
                if talk.write_all(b"x").is_err() {
                    break;
                }
            }
        });
        let client = WindowsClient::new(Patience {
            all: Duration::from_millis(600),
            ..PATIENCE
        });
        let start = Instant::now();
        let said = client.send("127.0.0.1", port, false, &question(2_000));
        assert_eq!(said, Err(NoAnswer::TooSlow(Place::Igdb)));
        assert!(start.elapsed() < Duration::from_secs(3));
        slow.join().unwrap();
    }

    #[test]
    fn a_place_that_is_not_there_is_said_to_be_out_of_reach() {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let client = WindowsClient::new(PATIENCE);
        assert_eq!(
            client.send("127.0.0.1", port, false, &question(100)),
            Err(NoAnswer::NotReached(Place::Igdb))
        );
        assert_eq!(
            client.send("no-such-place.invalid", 443, true, &question(100)),
            Err(NoAnswer::NotReached(Place::Igdb))
        );
    }

    /// Finding a place may take less time than a piece of an answer, so here only the number tells.
    #[test]
    fn a_wait_that_was_too_long_is_called_that() {
        assert_eq!(why(Place::Igdb, 12002), NoAnswer::TooSlow(Place::Igdb));
    }

    #[test]
    fn a_question_that_is_none_is_not_sent() {
        let client = WindowsClient::new(PATIENCE);
        let bad = Question {
            path: "/v4\r\nHost: elsewhere",
            ..question(100)
        };
        assert_eq!(client.ask(&bad), Err(NoAnswer::NotAsked(Place::Igdb)));
    }
}
