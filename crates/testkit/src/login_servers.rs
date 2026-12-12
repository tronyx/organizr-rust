//! Stand-ins for an LDAP server and an FTP server, for the login back ends.
//!
//! Each one listens on a port of this machine and speaks just enough of its protocol
//! for a login: LDAP binds, a search of one entry or of an equality filter under the
//! base, and the unbind, in the BER encoding of RFC 4511; and FTP `USER`, `PASS` and `QUIT`. Neither offers TLS. All names and
//! passwords are made up.

#![allow(
    clippy::indexing_slicing,
    clippy::expect_used,
    reason = "a stand-in for a test reads its own small messages"
)]

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

/// The account with which Organizr binds first.
pub const LDAP_SERVICE: (&str, &str) = ("cn=organizr,dc=example,dc=com", "the-bind-password");

/// The prefix of the names of people.
pub const LDAP_PREFIX: &str = "uid=";

/// The suffix of the names of people.
pub const LDAP_SUFFIX: &str = ",ou=people,dc=example,dc=com";

/// The base DN of the stand-in.
pub const LDAP_BASE: &str = "dc=example,dc=com";

/// The suffix of the user principal names of the stand-in, as Active Directory gives
/// them: `robin@example.com`.
pub const LDAP_PRINCIPAL_SUFFIX: &str = "@example.com";

/// The prefix of the down-level logon names of the stand-in, as Active Directory takes
/// them: `EXAMPLE\robin`.
pub const LDAP_DOMAIN_PREFIX: &str = "EXAMPLE\\";

/// An entry of the stand-in for an LDAP server.
#[derive(Debug, Clone, Copy)]
pub struct LdapEntry {
    /// The distinguished name.
    pub dn: &'static str,
    /// The password.
    pub password: &'static str,
    /// The value of `mail`, when the entry has one.
    pub mail: Option<&'static str>,
    /// The names of the account, by attribute, that a search can ask for. As in Active
    /// Directory, a bind also takes the `userPrincipalName`, and the `sAMAccountName`
    /// after [`LDAP_DOMAIN_PREFIX`].
    pub names: &'static [(&'static str, &'static str)],
}

/// The people of the stand-in: Robin with an address, and Kim without one.
pub const LDAP_PEOPLE: [LdapEntry; 2] = [
    LdapEntry {
        dn: "uid=robin,ou=people,dc=example,dc=com",
        password: "robin-ldap-password",
        mail: Some("robin@ldap.example.com"),
        names: &[
            ("uid", "robin"),
            ("sAMAccountName", "robin"),
            ("userPrincipalName", "robin@example.com"),
        ],
    },
    LdapEntry {
        dn: "uid=kim,ou=people,dc=example,dc=com",
        password: "kim-ldap-password",
        mail: None,
        names: &[("uid", "kim"), ("sAMAccountName", "kim")],
    },
];

type Log = Arc<Mutex<Vec<String>>>;

/// A running stand-in. It stops when the value is dropped.
#[derive(Debug)]
pub struct Listening {
    address: SocketAddr,
    seen: Log,
    task: JoinHandle<()>,
}

impl Listening {
    /// The port of the stand-in, on 127.0.0.1.
    pub fn port(&self) -> u16 {
        self.address.port()
    }

    /// What the stand-in got, oldest first. LDAP: `bind <name>`, `search <base>` (the
    /// scope "base"), `search <base> (<attribute>=<value>)` (the scope "subtree") and
    /// `unbind`. FTP: each command line, with the password of `PASS` as it came.
    pub fn seen(&self) -> Vec<String> {
        self.seen.lock().expect("the log can be locked").clone()
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn listen<F, Fut>(serve: F) -> Listening
where
    F: Fn(TcpStream, Log) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port is free");
    let address = listener.local_addr().expect("the port is known");
    let seen = Log::default();
    let log = Arc::clone(&seen);
    let task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(serve(stream, Arc::clone(&log)));
        }
    });
    Listening {
        address,
        seen,
        task,
    }
}

/// The sockets that hold the ports of [`closed_port`] until the test process ends.
static CLOSED_PORTS: Mutex<Vec<tokio::net::TcpSocket>> = Mutex::new(Vec::new());

/// A port of this machine on which nobody listens. A socket stays bound to it, without
/// listening, until the test process ends, so a connection to it is refused, and no other
/// test can be given the port in the meantime. A port that was opened and closed again
/// could be given to the stand-in server of a test that runs at the same time, which
/// would then answer.
pub fn closed_port() -> u16 {
    let socket = tokio::net::TcpSocket::new_v4().expect("a socket");
    socket
        .bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .expect("a port is free");
    let port = socket.local_addr().expect("the port is known").port();
    CLOSED_PORTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(socket);
    port
}

// --- LDAP ---------------------------------------------------------------------------

/// Reads the length of a BER element at `at`. Returns the length and the place of the
/// content.
fn ber_length(bytes: &[u8], at: usize) -> Option<(usize, usize)> {
    let first = *bytes.get(at)?;
    if first < 0x80 {
        return Some((usize::from(first), at + 1));
    }
    let count = usize::from(first & 0x7f);
    let mut length = 0usize;
    for index in 0..count {
        length = (length << 8) | usize::from(*bytes.get(at + 1 + index)?);
    }
    Some((length, at + 1 + count))
}

/// The elements in a run of BER: their tags and their contents.
fn ber_elements(bytes: &[u8]) -> Vec<(u8, &[u8])> {
    let mut elements = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let tag = bytes[at];
        let Some((length, start)) = ber_length(bytes, at + 1) else {
            break;
        };
        let Some(content) = bytes.get(start..start + length) else {
            break;
        };
        elements.push((tag, content));
        at = start + length;
    }
    elements
}

/// One BER element.
fn ber(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let length = content.len();
    if length < 0x80 {
        out.push(u8::try_from(length).expect("it is small"));
    } else {
        let bytes = u32::try_from(length).expect("it fits").to_be_bytes();
        out.push(0x84);
        out.extend_from_slice(&bytes);
    }
    out.extend_from_slice(content);
    out
}

/// An LDAP result: the code, an empty matched DN and an empty text.
fn ldap_result(tag: u8, code: u8) -> Vec<u8> {
    let mut content = ber(0x0a, &[code]);
    content.extend(ber(0x04, b""));
    content.extend(ber(0x04, b""));
    ber(tag, &content)
}

fn ldap_message(id: &[u8], operation: &[u8]) -> Vec<u8> {
    let mut content = ber(0x02, id);
    content.extend_from_slice(operation);
    ber(0x30, &content)
}

/// Reads one LDAP message from the connection.
async fn read_message(stream: &mut TcpStream) -> Option<Vec<u8>> {
    let mut head = [0u8; 2];
    stream.read_exact(&mut head).await.ok()?;
    let mut whole = head.to_vec();
    let length = if head[1] < 0x80 {
        usize::from(head[1])
    } else {
        let mut bytes = vec![0u8; usize::from(head[1] & 0x7f)];
        stream.read_exact(&mut bytes).await.ok()?;
        whole.extend_from_slice(&bytes);
        bytes
            .iter()
            .fold(0usize, |length, byte| (length << 8) | usize::from(*byte))
    };
    let mut content = vec![0u8; length];
    stream.read_exact(&mut content).await.ok()?;
    whole.extend_from_slice(&content);
    Some(whole)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The answer of the stand-in to a bind.
fn bind_code(entries: &[LdapEntry], anonymous: bool, name: &str, password: &str) -> u8 {
    if name.is_empty() && password.is_empty() {
        return if anonymous { 0 } else { 48 };
    }
    if name == LDAP_SERVICE.0 && password == LDAP_SERVICE.1 {
        return 0;
    }
    let fits = entries.iter().any(|entry| {
        let named = entry.dn.eq_ignore_ascii_case(name)
            || entry.names.iter().any(|(attribute, value)| {
                (attribute.eq_ignore_ascii_case("userPrincipalName")
                    && value.eq_ignore_ascii_case(name))
                    || (attribute.eq_ignore_ascii_case("sAMAccountName")
                        && name
                            .strip_prefix(LDAP_DOMAIN_PREFIX)
                            .is_some_and(|account| value.eq_ignore_ascii_case(account)))
            });
        named && !password.is_empty() && entry.password == password
    });
    if fits { 0 } else { 49 }
}

/// The entries that a search finds: the entry of the base for the scope "base", and
/// the entries under the base that fit an equality filter for the scope "subtree".
/// `None` when the base names no entry.
fn found<'e>(entries: &'e [LdapEntry], body: &[u8], log: &Log) -> Option<Vec<&'e LdapEntry>> {
    let fields = ber_elements(body);
    let base = fields.first().map_or_default(|field| text(field.1));
    // The scope is an enumeration: 0 is "base", 2 is "subtree".
    let subtree = fields.get(1).is_some_and(|field| field.1 == [2]);
    if !subtree {
        log.lock().expect("it locks").push(format!("search {base}"));
        return entries
            .iter()
            .find(|entry| entry.dn.eq_ignore_ascii_case(&base))
            .map(|entry| vec![entry]);
    }
    // An equality filter holds the attribute and the value.
    let pair = fields
        .get(6)
        .filter(|field| field.0 == 0xa3)
        .map(|field| ber_elements(field.1));
    let (attribute, value) = match pair.as_deref() {
        Some([(0x04, attribute), (0x04, value)]) => (text(attribute), text(value)),
        _ => (String::new(), String::new()),
    };
    log.lock()
        .expect("it locks")
        .push(format!("search {base} ({attribute}={value})"));
    let under = format!(",{}", base.to_lowercase());
    Some(
        entries
            .iter()
            .filter(|entry| entry.dn.to_lowercase().ends_with(&under))
            .filter(|entry| {
                entry.names.iter().any(|(name, named)| {
                    name.eq_ignore_ascii_case(&attribute) && named.eq_ignore_ascii_case(&value)
                })
            })
            .collect(),
    )
}

/// The answer of the stand-in to a search: each entry found with its `mail`, and the
/// end of the search.
fn search_answer(id: &[u8], body: &[u8], entries: &[LdapEntry], log: &Log) -> Vec<u8> {
    let Some(found) = found(entries, body, log) else {
        return ldap_message(id, &ldap_result(0x65, 32));
    };
    let mut out = Vec::new();
    for entry in found {
        let mut attributes = Vec::new();
        if let Some(mail) = entry.mail {
            let mut attribute = ber(0x04, b"mail");
            attribute.extend(ber(0x31, &ber(0x04, mail.as_bytes())));
            attributes.extend(ber(0x30, &attribute));
        }
        let mut answer = ber(0x04, entry.dn.as_bytes());
        answer.extend(ber(0x30, &attributes));
        out.extend(ldap_message(id, &ber(0x64, &answer)));
    }
    out.extend(ldap_message(id, &ldap_result(0x65, 0)));
    out
}

async fn serve_ldap(mut stream: TcpStream, log: Log, entries: Vec<LdapEntry>, anonymous: bool) {
    while let Some(message) = read_message(&mut stream).await {
        let Some((0x30, content)) = ber_elements(&message).first().copied() else {
            return;
        };
        let parts = ber_elements(content);
        let (Some((0x02, id)), Some((operation, body))) =
            (parts.first().copied(), parts.get(1).copied())
        else {
            return;
        };
        let answer = match operation {
            // A bind: the version, the name, and the simple password.
            0x60 => {
                let fields = ber_elements(body);
                let name = fields.get(1).map_or_default(|field| text(field.1));
                let password = fields.get(2).map_or_default(|field| text(field.1));
                log.lock().expect("it locks").push(format!("bind {name}"));
                let code = bind_code(&entries, anonymous, &name, &password);
                ldap_message(id, &ldap_result(0x61, code))
            }
            // A search: of one entry by its name, or of a filter under the base.
            0x63 => search_answer(id, body, &entries, &log),
            // An unbind ends the connection.
            0x42 => {
                log.lock().expect("it locks").push("unbind".to_owned());
                return;
            }
            // Anything else, for example StartTLS, is refused with "protocol error".
            other => {
                log.lock()
                    .expect("it locks")
                    .push(format!("operation {other:#x}"));
                ldap_message(id, &ldap_result(0x78, 2))
            }
        };
        if stream.write_all(&answer).await.is_err() {
            return;
        }
    }
}

/// A stand-in for an LDAP server with the account of [`LDAP_SERVICE`] and the
/// [`LDAP_PEOPLE`]. With `anonymous`, a bind without a name succeeds too.
pub async fn ldap_server(anonymous: bool) -> Listening {
    listen(move |stream, log| serve_ldap(stream, log, LDAP_PEOPLE.to_vec(), anonymous)).await
}

// --- FTP ----------------------------------------------------------------------------

/// The accounts of the stand-in for an FTP server: name and password. As many real
/// servers do, it also lets `anonymous` and `ftp` in with any password.
pub const FTP_USERS: [(&str, &str); 1] = [("robin", "robin-ftp-password")];

async fn serve_ftp(stream: TcpStream, log: Log) {
    let (reader, mut writer) = stream.into_split();
    let mut lines = BufReader::new(reader).lines();
    if writer
        .write_all(b"220 Stand-in FTP ready\r\n")
        .await
        .is_err()
    {
        return;
    }
    let mut user = String::new();
    while let Ok(Some(line)) = lines.next_line().await {
        log.lock().expect("it locks").push(line.clone());
        let (command, argument) = line.split_once(' ').unwrap_or((line.as_str(), ""));
        let answer = match command.to_uppercase().as_str() {
            "USER" => {
                argument.clone_into(&mut user);
                "331 Password required\r\n"
            }
            "PASS" => {
                let anonymous = ["anonymous", "ftp"]
                    .iter()
                    .any(|name| user.eq_ignore_ascii_case(name));
                if anonymous || FTP_USERS.contains(&(user.as_str(), argument)) {
                    "230 Logged in\r\n"
                } else {
                    "530 Login incorrect\r\n"
                }
            }
            "QUIT" => {
                let _ = writer.write_all(b"221 Goodbye\r\n").await;
                return;
            }
            "AUTH" => "504 AUTH TLS is not offered\r\n",
            _ => "502 Command not implemented\r\n",
        };
        if writer.write_all(answer.as_bytes()).await.is_err() {
            return;
        }
    }
}

/// A stand-in for an FTP server with the accounts of [`FTP_USERS`], without TLS.
pub async fn ftp_server() -> Listening {
    listen(serve_ftp).await
}
