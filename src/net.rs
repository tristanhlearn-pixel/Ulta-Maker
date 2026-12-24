//! Multiplayer over UDP. One player hosts, others join by address. Messages are either sure (they arrive,
//! once, in order) or fast (the newest matters, a lost one does not). What is in them is up to scripts;
//! `world.net` in the prelude builds shared entities on top.
use mlua::prelude::*;
use std::collections::BTreeMap;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

const MAGIC: [u8; 4] = *b"UM01";
/// Fits every common network without being split on the way.
const MOST: usize = 1100;
/// Seconds without a word after which a player counts as gone. Longer in tests, where drawing a picture
/// can keep an engine busy for a while.
pub static PATIENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(8);
const LARGEST: usize = 1 << 20;

const HELLO: u8 = 0;
const WELCOME: u8 = 1;
const REFUSED: u8 = 2;
const FAST: u8 = 3;
const SURE: u8 = 4;
const ACK: u8 = 5;
const PING: u8 = 6;
const PONG: u8 = 7;
const BYE: u8 = 8;

struct Peer {
    addr: SocketAddr,
    id: u16,
    name: String,
    /// Known only to both ends, so that strangers cannot speak for a player.
    key: u64,
    heard: Instant,
    pinged: Instant,
    ping: f32,
    next: u32,
    waiting: BTreeMap<u32, (Vec<u8>, Instant, u32)>,
    expect: u32,
    early: BTreeMap<u32, Vec<u8>>,
    partial: Vec<u8>,
}

pub enum Event {
    /// A player came (for the host), or the host let us in.
    Joined(u16, String),
    Left(u16, String),
    Failed(String),
    Message(u16, Vec<u8>),
}

pub struct Net {
    sock: UdpSocket,
    pub host: bool,
    pub me: u16,
    name: String,
    /// Both sides must run the same game.
    game: u64,
    most: usize,
    peers: Vec<Peer>,
    /// Still knocking at the host's door.
    knock: Option<(SocketAddr, Instant, Instant)>,
    started: Instant,
    refused: Vec<(SocketAddr, Instant)>,
}

fn random() -> u64 {
    std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), Instant::now())
}

impl Net {
    pub fn host(port: u16, most: usize, name: &str, game: u64) -> Result<Net, String> {
        let sock = UdpSocket::bind(("0.0.0.0", port)).map_err(|e| format!("cannot host on port {port}: {e}"))?;
        Net::with(sock, true, most, name, game, None)
    }
    pub fn join(addr: &str, name: &str, game: u64) -> Result<Net, String> {
        let full = if addr.contains(':') { addr.to_string() } else { format!("{addr}:7777") };
        let to = full.to_socket_addrs().map_err(|e| format!("cannot find \"{addr}\": {e}"))?.find(|a| a.is_ipv4()).ok_or_else(|| format!("cannot find \"{addr}\""))?;
        let sock = UdpSocket::bind(("0.0.0.0", 0)).map_err(|e| format!("no network: {e}"))?;
        let now = Instant::now();
        Net::with(sock, false, 1, name, game, Some((to, now, now - Duration::from_secs(9))))
    }
    fn with(sock: UdpSocket, host: bool, most: usize, name: &str, game: u64, knock: Option<(SocketAddr, Instant, Instant)>) -> Result<Net, String> {
        sock.set_nonblocking(true).map_err(|e| e.to_string())?;
        Ok(Net { sock, host, me: host as u16, name: name.chars().take(32).collect(), game, most, peers: vec![], knock, started: Instant::now(), refused: vec![] })
    }
    pub fn port(&self) -> u16 {
        self.sock.local_addr().map_or(0, |a| a.port())
    }
    pub fn players(&self) -> Vec<(u16, String, f32)> {
        self.peers.iter().map(|p| (p.id, p.name.clone(), p.ping)).collect()
    }
    fn raw(&self, to: SocketAddr, kind: u8, key: u64, body: &[u8]) {
        let mut b = Vec::with_capacity(13 + body.len());
        b.extend(MAGIC);
        b.push(kind);
        b.extend(key.to_le_bytes());
        b.extend(body);
        let _ = self.sock.send_to(&b, to);
    }

    /// Sends to one player, or to everybody the machine is connected with.
    pub fn send(&mut self, to: Option<u16>, but: Option<u16>, data: &[u8], sure: bool) {
        if data.len() > LARGEST { return; }
        let now = Instant::now();
        for i in 0..self.peers.len() {
            let p = &mut self.peers[i];
            if to.is_some_and(|t| t != p.id) || but == Some(p.id) { continue; }
            if !sure && data.len() <= MOST { let (a, k) = (p.addr, p.key); self.raw(a, FAST, k, data); continue; }
            let n = data.len().div_ceil(MOST).max(1);
            for (j, c) in data.chunks(MOST).chain(data.is_empty().then_some(&[][..])).enumerate() {
                let p = &mut self.peers[i];
                let seq = p.next;
                p.next += 1;
                let mut b = seq.to_le_bytes().to_vec();
                b.push((j + 1 < n) as u8);
                b.extend(c);
                p.waiting.insert(seq, (b.clone(), now, 0));
                let (a, k, near) = (p.addr, p.key, p.waiting.len() <= 256);
                // A long message is let out bit by bit as answers come back.
                if near { self.raw(a, SURE, k, &b); }
            }
        }
    }

    pub fn poll(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        let mut buf = [0u8; 2048];
        let now = Instant::now();
        for _ in 0..4000 {
            let (n, from) = match self.sock.recv_from(&mut buf) {
                Ok(x) => x,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                // Windows reports here that an earlier packet found nobody.
                Err(_) => continue,
            };
            if n < 13 || buf[..4] != MAGIC { continue; }
            let (kind, key, body) = (buf[4], u64::from_le_bytes(buf[5..13].try_into().unwrap()), &buf[13..n]);
            match kind {
                HELLO if self.host => { if let Some(e) = self.greet(from, body) { out.push(e); } }
                WELCOME if !self.host && self.knock.is_some_and(|k| k.0 == from) && body.len() >= 2 => {
                    let id = u16::from_le_bytes([body[0], body[1]]);
                    self.me = id;
                    self.knock = None;
                    self.peers.push(Peer::new(from, 1, String::from_utf8_lossy(&body[2..]).into(), key));
                    out.push(Event::Joined(id, self.name.clone()));
                }
                REFUSED if !self.host && self.knock.is_some_and(|k| k.0 == from) => { self.knock = None; out.push(Event::Failed(String::from_utf8_lossy(body).into())); }
                _ => {
                    let Some(i) = self.peers.iter().position(|p| p.addr == from && p.key == key) else { continue };
                    self.peers[i].heard = now;
                    match kind {
                        FAST => out.push(Event::Message(self.peers[i].id, body.to_vec())),
                        SURE if body.len() >= 5 => {
                            let seq = u32::from_le_bytes(body[..4].try_into().unwrap());
                            self.raw(from, ACK, key, &body[..4]);
                            let p = &mut self.peers[i];
                            if seq < p.expect || seq > p.expect + 4096 { continue; }
                            p.early.insert(seq, body[4..].to_vec());
                            while let Some(b) = p.early.remove(&p.expect) {
                                p.expect += 1;
                                p.partial.extend(&b[1..]);
                                if b[0] == 0 { out.push(Event::Message(p.id, std::mem::take(&mut p.partial))); } else if p.partial.len() > LARGEST { p.partial.clear(); }
                            }
                        }
                        ACK if body.len() >= 4 => { let p = &mut self.peers[i]; p.waiting.remove(&u32::from_le_bytes(body[..4].try_into().unwrap())); }
                        PING => self.raw(from, PONG, key, body),
                        PONG if body.len() >= 8 => { let t = u64::from_le_bytes(body[..8].try_into().unwrap()); let p = &mut self.peers[i]; let ms = (self.started.elapsed().as_micros() as u64).saturating_sub(t) as f32 / 1e3; p.ping = if p.ping == 0.0 { ms } else { p.ping * 0.8 + ms * 0.2 }; }
                        BYE => { let p = self.peers.remove(i); out.push(Event::Left(p.id, p.name)); }
                        _ => {}
                    }
                }
            }
        }
        // Whatever has not been answered goes out again, more patiently each time.
        let mut again = Vec::new();
        for p in &mut self.peers {
            let wait = Duration::from_secs_f32((p.ping * 1.6 / 1e3).clamp(0.06, 0.6));
            for (_, (b, at, n)) in p.waiting.iter_mut().take(256) { if at.elapsed() > wait * (1 << (*n).min(4)) { *at = now; *n += 1; again.push((p.addr, SURE, p.key, b.clone())); } }
            if p.pinged.elapsed() > Duration::from_millis(500) { p.pinged = now; again.push((p.addr, PING, p.key, (self.started.elapsed().as_micros() as u64).to_le_bytes().to_vec())); }
        }
        for (a, k, key, b) in again { self.raw(a, k, key, &b); }
        let mut i = 0;
        while i < self.peers.len() { if self.peers[i].heard.elapsed().as_secs() >= PATIENCE.load(std::sync::atomic::Ordering::Relaxed) { let p = self.peers.remove(i); out.push(Event::Left(p.id, p.name)); } else { i += 1; } }
        if let Some((to, since, last)) = self.knock {
            if since.elapsed() > Duration::from_secs(10) { self.knock = None; out.push(Event::Failed(format!("{to} does not answer. Is the game hosted there, and does its firewall let UDP through?"))); }
            else if last.elapsed() > Duration::from_millis(300) { self.knock = Some((to, since, now)); let mut b = self.game.to_le_bytes().to_vec(); b.extend(self.name.as_bytes()); self.raw(to, HELLO, 0, &b); }
        }
        out
    }

    fn greet(&mut self, from: SocketAddr, body: &[u8]) -> Option<Event> {
        let welcome = |me: &Net, p: &Peer| { let mut b = p.id.to_le_bytes().to_vec(); b.extend(me.name.as_bytes()); me.raw(p.addr, WELCOME, p.key, &b); };
        // The welcome was lost, or the same player knocks twice.
        if let Some(p) = self.peers.iter().find(|p| p.addr == from) { welcome(self, p); return None; }
        if body.len() < 8 { return None; }
        let no = |t: &str| self.raw(from, REFUSED, 0, t.as_bytes());
        if u64::from_le_bytes(body[..8].try_into().unwrap()) != self.game { no("the host runs a different game or version"); return None; }
        if self.peers.len() + 1 >= self.most { no("the game is full"); return None; }
        self.refused.retain(|r| r.1.elapsed() < Duration::from_secs(30));
        let id = (2..=u16::MAX).find(|i| self.peers.iter().all(|p| p.id != *i))?;
        let name: String = String::from_utf8_lossy(&body[8..]).chars().filter(|c| !c.is_control()).take(32).collect();
        let p = Peer::new(from, id, if name.is_empty() { format!("player {id}") } else { name.clone() }, random());
        welcome(self, &p);
        let e = Event::Joined(id, p.name.clone());
        self.peers.push(p);
        Some(e)
    }
}

impl Peer {
    fn new(addr: SocketAddr, id: u16, name: String, key: u64) -> Peer {
        let now = Instant::now();
        Peer { addr, id, name, key, heard: now, pinged: now - Duration::from_secs(1), ping: 0.0, next: 0, waiting: BTreeMap::new(), expect: 0, early: BTreeMap::new(), partial: vec![] }
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        for p in &self.peers { for _ in 0..2 { self.raw(p.addr, BYE, p.key, &[]); } }
    }
}

// ---------------------------------------------------------------- values

/// Plain values as bytes: nil, booleans, numbers, vectors, strings and tables of them.
pub fn pack(v: &LuaValue, out: &mut Vec<u8>, depth: u32) -> LuaResult<()> {
    let bad = |t: &str| Err(LuaError::runtime(format!("net: {t} cannot be sent; send numbers, strings, booleans, vectors and tables of them, and entities by their `net.id`")));
    match v {
        LuaValue::Nil => out.push(0),
        LuaValue::Boolean(b) => out.push(1 + *b as u8),
        LuaValue::Integer(i) if (-32768..32768).contains(&(*i as i64)) => { out.push(3); out.extend((*i as i16).to_le_bytes()); }
        LuaValue::Integer(i) => { out.push(4); out.extend((*i as f64).to_le_bytes()); }
        LuaValue::Number(n) if n.fract() == 0.0 && n.abs() < 32768.0 => { out.push(3); out.extend((*n as i16).to_le_bytes()); }
        LuaValue::Number(n) => { out.push(4); out.extend(n.to_le_bytes()); }
        LuaValue::Vector(p) => { out.push(5); for x in [p.x(), p.y(), p.z()] { out.extend(x.to_le_bytes()); } }
        LuaValue::String(s) => { let b = s.as_bytes(); out.push(6); out.extend((b.len() as u32).to_le_bytes()); out.extend(&*b); }
        LuaValue::Table(t) => {
            if depth > 12 { return bad("a table inside itself"); }
            out.push(7);
            for p in t.pairs::<LuaValue, LuaValue>() { let (k, x) = p?; pack(&k, out, depth + 1)?; pack(&x, out, depth + 1)?; }
            out.push(0);
        }
        LuaValue::UserData(_) => return bad("this value"),
        _ => return bad("a function"),
    }
    if out.len() > LARGEST { return bad("more than a megabyte at once"); }
    Ok(())
}

pub fn unpack(lua: &Lua, b: &mut &[u8], depth: u32) -> LuaResult<LuaValue> {
    let short = || LuaError::runtime("net: broken message");
    fn take<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> { let (a, r) = b.split_at_checked(n)?; *b = r; Some(a) }
    let kind = take(b, 1).ok_or_else(short)?[0];
    Ok(match kind {
        0 => LuaNil,
        1 | 2 => LuaValue::Boolean(kind == 2),
        3 => LuaValue::Number(i16::from_le_bytes(take(b, 2).ok_or_else(short)?.try_into().unwrap()) as f64),
        4 => LuaValue::Number(f64::from_le_bytes(take(b, 8).ok_or_else(short)?.try_into().unwrap())),
        5 => { let r = take(b, 12).ok_or_else(short)?; let f = |i: usize| f32::from_le_bytes(r[i..i + 4].try_into().unwrap()); LuaValue::Vector(LuaVector::new(f(0), f(4), f(8))) }
        6 => { let n = u32::from_le_bytes(take(b, 4).ok_or_else(short)?.try_into().unwrap()) as usize; LuaValue::String(lua.create_string(take(b, n).ok_or_else(short)?)?) }
        7 if depth <= 12 => {
            let t = lua.create_table()?;
            loop {
                let k = unpack(lua, b, depth + 1)?;
                if k.is_nil() || matches!(k, LuaValue::Number(n) if n.is_nan()) { break; }
                t.raw_set(k, unpack(lua, b, depth + 1)?)?;
            }
            LuaValue::Table(t)
        }
        _ => return Err(short()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(nets: &mut [&mut Net], ms: u64) -> Vec<Vec<Event>> {
        let mut out: Vec<Vec<Event>> = nets.iter().map(|_| vec![]).collect();
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(ms) { for (n, o) in nets.iter_mut().zip(&mut out) { o.extend(n.poll()); } std::thread::sleep(Duration::from_millis(1)); }
        out
    }

    #[test]
    fn players_meet_and_every_message_arrives_in_order() {
        let mut h = Net::host(0, 3, "Ada", 7).unwrap();
        let at = format!("127.0.0.1:{}", h.port());
        let (mut a, mut b) = (Net::join(&at, "Bob", 7).unwrap(), Net::join(&at, "Cy", 7).unwrap());
        run(&mut [&mut h, &mut a, &mut b], 80);
        assert_eq!(h.players().len(), 2);
        assert!(a.me >= 2 && b.me >= 2 && a.me != b.me);
        // A full house and a different game are both turned away with a reason.
        let (mut c, mut d) = (Net::join(&at, "Di", 7).unwrap(), Net::join(&at, "Ed", 8).unwrap());
        let e = run(&mut [&mut h, &mut c, &mut d], 60);
        assert!(matches!(&e[1][..], [Event::Failed(t)] if t.contains("full")) && matches!(&e[2][..], [Event::Failed(t)] if t.contains("different")));
        for i in 0..200u32 { h.send(None, None, &i.to_le_bytes(), true); }
        let big: Vec<u8> = (0..90_000u32).map(|i| (i * 7) as u8).collect();
        h.send(Some(a.me), None, &big, true);
        let e = run(&mut [&mut h, &mut a, &mut b], 400);
        let got = |e: &Vec<Event>| e.iter().filter_map(|e| if let Event::Message(1, m) = e { Some(m.clone()) } else { None }).collect::<Vec<_>>();
        let (ga, gb) = (got(&e[1]), got(&e[2]));
        assert_eq!((ga.len(), gb.len()), (201, 200));
        assert!((0..200u32).all(|i| ga[i as usize] == i.to_le_bytes() && gb[i as usize] == i.to_le_bytes()));
        assert_eq!(ga[200], big);
        let id = b.me;
        drop(b);
        let e = run(&mut [&mut h, &mut a], 40);
        assert!(e[0].iter().any(|e| matches!(e, Event::Left(i, n) if *i == id && n == "Cy")));
    }

    #[test]
    fn values_survive_and_nonsense_is_refused() {
        let lua = Lua::new();
        let v: LuaValue = lua.load("return { 1, 2.5, 'x', true, pos = vector.create(1, 2, 3), deep = { a = { b = -70000 } } }").eval().unwrap();
        let mut b = Vec::new();
        pack(&v, &mut b, 0).unwrap();
        let w = unpack(&lua, &mut &b[..], 0).unwrap();
        lua.globals().set("w", w).unwrap();
        assert!(lua.load("return w[1] == 1 and w[2] == 2.5 and w[3] == 'x' and w[4] and w.pos.y == 2 and w.deep.a.b == -70000").eval::<bool>().unwrap());
        for n in 0..b.len() { let _ = unpack(&lua, &mut &b[..n], 0); }
        assert!(unpack(&lua, &mut &[7u8, 6, 255, 255, 255, 255][..], 0).is_err());
        let f: LuaValue = lua.load("return { function() end }").eval().unwrap();
        assert!(pack(&f, &mut vec![], 0).is_err());
    }
}
