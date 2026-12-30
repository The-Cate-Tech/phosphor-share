// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Finding devices, and connections in both directions. Only the local network: addresses
//! out on the internet are neither answered nor called (D18).

use crate::engine::{Device, Event, Inner};
use crate::proto::{self, Info};
use crate::text::device_name;
use crate::{receive, PORT};
use device_trust::{tls, Fp};
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Body, Bytes, Frame, Incoming, SizeHint};
use hyper::client::conn::http1::SendRequest;
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{mpsc, OwnedSemaphorePermit, Semaphore};
use tokio::time::timeout;

const GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 167);
const API: &str = "/api/localsend/v2/";
/// Metadata only. LocalSend can put small pictures of the files in it.
const LARGEST_NOTE: usize = 4 << 20;

// ---------------------------------------------------------------- this PC's addresses

#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub ip: Ipv4Addr,
    pub mask: Ipv4Addr,
}

/// Network cards that reach other devices directly. Not VPN tunnels: they'd carry the
/// announcement to whoever runs the VPN.
pub fn cards() -> Vec<Card> {
    let mut v = Vec::new();
    unsafe {
        let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut list) != 0 {
            return v;
        }
        let mut at = list;
        while !at.is_null() {
            let i = &*at;
            at = i.ifa_next;
            let f = i.ifa_flags as i32;
            let up = f & libc::IFF_UP != 0 && f & libc::IFF_MULTICAST != 0 && f & (libc::IFF_LOOPBACK | libc::IFF_POINTOPOINT) == 0;
            if !up || i.ifa_addr.is_null() || i.ifa_netmask.is_null() || (*i.ifa_addr).sa_family as i32 != libc::AF_INET {
                continue;
            }
            let get = |a: *const libc::sockaddr| Ipv4Addr::from(u32::from_be((*(a as *const libc::sockaddr_in)).sin_addr.s_addr));
            v.push(Card { ip: get(i.ifa_addr), mask: get(i.ifa_netmask) });
        }
        libc::freeifaddrs(list);
    }
    v
}

/// On the same network, a private address, or a Tailscale one.
pub fn near(ip: IpAddr) -> bool {
    let IpAddr::V4(ip) = ip else { return false };
    let [a, b, ..] = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || (a == 100 && (64..128).contains(&b))
        || (!ip.is_multicast()
            && !ip.is_broadcast()
            && cards().iter().any(|c| !c.mask.is_unspecified() && u32::from(c.ip) & u32::from(c.mask) == u32::from(ip) & u32::from(c.mask)))
}

// ---------------------------------------------------------------- what goes out

/// A body whose length is known, from memory or from a file as it's read.
pub struct Out {
    pub rx: Option<mpsc::Receiver<std::io::Result<Bytes>>>,
    pub one: Option<Bytes>,
    pub left: u64,
}

impl Out {
    pub fn of(b: Vec<u8>) -> Out {
        Out { left: b.len() as u64, one: Some(b.into()), rx: None }
    }
}

impl Body for Out {
    type Data = Bytes;
    type Error = std::io::Error;
    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context) -> Poll<Option<Result<Frame<Bytes>, std::io::Error>>> {
        let next = match (self.one.take(), &mut self.rx) {
            (Some(b), _) if !b.is_empty() => Poll::Ready(Some(Ok(b))),
            (_, Some(rx)) => rx.poll_recv(cx),
            _ => Poll::Ready(None),
        };
        next.map(|b| {
            b.map(|b| {
                b.map(|b| {
                    self.left = self.left.saturating_sub(b.len() as u64);
                    Frame::data(b)
                })
            })
        })
    }
    fn is_end_stream(&self) -> bool {
        self.left == 0
    }
    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.left)
    }
}

pub struct Line {
    pub http: SendRequest<Out>,
    pub fp: Fp,
}

/// Opens an encrypted line. With `expected`, only to exactly that device.
pub async fn connect(me: &Inner, to: SocketAddr, expected: Option<Fp>) -> Result<Line, String> {
    if !near(to.ip()) {
        return Err("That address isn't on your own network".into());
    }
    let c = Arc::new(tls::client(&me.me, expected)?);
    let work = async {
        let tcp = TcpStream::connect(to).await.map_err(|e| match e.kind() {
            std::io::ErrorKind::ConnectionRefused => "Nothing is listening there. Is LocalSend or Share open on it?".to_string(),
            _ => format!("It can't be reached: {e}"),
        })?;
        let _ = tcp.set_nodelay(true);
        let name = rustls::pki_types::ServerName::from(to.ip());
        let t = tokio_rustls::TlsConnector::from(c).connect(name, tcp).await.map_err(|e| {
            if expected.is_some() && e.to_string().contains("ApplicationVerificationFailure") {
                "Another device answered in its place, so nothing was sent.".to_string()
            } else {
                format!("No secure connection: {e}")
            }
        })?;
        let fp = tls::peer(t.get_ref().1).ok_or("It didn't say who it is")?;
        let (http, line) = hyper::client::conn::http1::handshake(TokioIo::new(t)).await.map_err(|e| e.to_string())?;
        tokio::spawn(line);
        Ok(Line { http, fp })
    };
    timeout(Duration::from_secs(8), work).await.unwrap_or(Err("It didn't answer".into()))
}

pub fn post(path: &str, json: bool, body: Out) -> Request<Out> {
    Request::post(format!("{API}{path}"))
        .header("host", "device")
        .header("content-type", if json { "application/json" } else { "application/octet-stream" })
        .body(body)
        .expect("a request made of fixed parts")
}

pub async fn read_note(b: Incoming) -> Option<Vec<u8>> {
    let c = timeout(Duration::from_secs(20), Limited::new(b, LARGEST_NOTE).collect()).await.ok()?.ok()?;
    Some(c.to_bytes().to_vec())
}

/// Says hello, and learns from the answer and the key who is there.
pub async fn greet(me: &Arc<Inner>, to: SocketAddr, claimed: Option<Fp>) -> Result<Device, String> {
    let mut l = connect(me, to, claimed).await?;
    if l.fp == me.me.fp {
        return Err("That's this PC".into());
    }
    let r = post("register", true, Out::of(serde_json::to_vec(&me.info(None)).unwrap_or_default()));
    let r = timeout(Duration::from_secs(8), l.http.send_request(r)).await.map_err(|_| "It didn't answer")?.map_err(|e| e.to_string())?;
    if !r.status().is_success() {
        return Err("It answered, but not like LocalSend".into());
    }
    let i: Info = read_note(r.into_body()).await.and_then(|b| serde_json::from_slice(&b).ok()).ok_or("It answered, but not like LocalSend")?;
    Ok(learn(me, l.fp, &i, to))
}

pub fn learn(me: &Arc<Inner>, fp: Fp, i: &Info, addr: SocketAddr) -> Device {
    let d = Device {
        key: fp,
        name: device_name(&i.alias),
        is_share: i.device_model.as_deref() == Some(proto::MODEL),
        kind: i.device_type.clone().filter(|k| ["mobile", "desktop", "web", "headless", "server"].contains(&k.as_str())).unwrap_or("desktop".into()),
        addr,
        seen: Instant::now(),
    };
    let mut l = me.devices.lock().unwrap();
    if l.len() >= 200 && !l.contains_key(&fp) {
        return d;
    }
    let old = l.insert(fp, d.clone());
    drop(l);
    if old.is_none_or(|o| (o.name, o.addr, o.is_share) != (d.name.clone(), d.addr, d.is_share)) {
        me.tell(Event::Devices);
    }
    d
}

// ---------------------------------------------------------------- announcing

pub fn multicast_socket() -> std::io::Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    s.set_nonblocking(true)?;
    s.set_multicast_ttl_v4(1)?;
    s.set_multicast_loop_v4(true)?; // LocalSend may run on this same PC
    s.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORT)).into())?;
    UdpSocket::from_std(s.into())
}

pub async fn announce(me: &Arc<Inner>, announce: bool) {
    let Some(u) = &me.udp else { return };
    let note = serde_json::to_vec(&me.info(Some(announce))).unwrap_or_default();
    for c in cards() {
        let s = socket2::SockRef::from(&**u);
        // Joining twice is an error that means it's already done.
        let _ = s.join_multicast_v4(&GROUP, &c.ip);
        if s.set_multicast_if_v4(&c.ip).is_ok() {
            let _ = u.send_to(&note, SocketAddrV4::new(GROUP, PORT)).await;
        }
    }
}

pub async fn listen_for_others(me: Arc<Inner>, u: Arc<UdpSocket>) {
    let mut b = vec![0u8; 8192];
    let busy = Arc::new(Semaphore::new(16));
    let mut last: HashMap<IpAddr, Instant> = HashMap::new();
    loop {
        let (n, from) = match u.recv_from(&mut b).await {
            Ok(x) => x,
            Err(_) => {
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
        };
        let Ok(i) = serde_json::from_slice::<Info>(&b[..n]) else { continue };
        let Some(fp) = Fp::parse(&i.fingerprint) else { continue };
        if fp == me.me.fp || i.protocol != "https" || i.port == 0 || !near(from.ip()) {
            continue;
        }
        // One greeting at a time per address, so nobody can make this PC knock on others.
        last.retain(|_, t| t.elapsed() < Duration::from_secs(60));
        if last.len() > 500 || last.get(&from.ip()).is_some_and(|t| t.elapsed() < Duration::from_millis(700)) {
            continue;
        }
        last.insert(from.ip(), Instant::now());
        let Ok(p) = busy.clone().try_acquire_owned() else { continue };
        let me = me.clone();
        tokio::spawn(async move {
            let _p = p;
            let there = SocketAddr::new(from.ip(), i.port);
            if greet(&me, there, Some(fp)).await.is_err() && i.announce != Some(false) {
                announce(&me, false).await;
            }
        });
    }
}

// ---------------------------------------------------------------- answering

pub type Answer = Response<Full<Bytes>>;

pub fn say(code: u16, message: &str) -> Answer {
    let b = if code == 204 || (code == 200 && message.is_empty()) { String::new() } else { serde_json::json!({ "message": message }).to_string() };
    json(code, b)
}
pub fn json(code: u16, b: String) -> Answer {
    let mut r = Response::new(Full::new(b.into()));
    *r.status_mut() = StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    r.headers_mut().insert("content-type", hyper::header::HeaderValue::from_static("application/json"));
    r
}

/// Room for 64 connections, and no more than 12 from one address.
struct Doors {
    all: Arc<Semaphore>,
    each: Mutex<HashMap<IpAddr, usize>>,
}
struct Seat(Arc<Doors>, IpAddr, #[allow(dead_code)] OwnedSemaphorePermit);
impl Doors {
    fn seat(self: &Arc<Doors>, ip: IpAddr) -> Option<Seat> {
        let p = self.all.clone().try_acquire_owned().ok()?;
        let mut e = self.each.lock().unwrap();
        let n = e.entry(ip).or_default();
        if *n >= 12 {
            return None;
        }
        *n += 1;
        Some(Seat(self.clone(), ip, p))
    }
}
impl Drop for Seat {
    fn drop(&mut self) {
        let mut e = self.0.each.lock().unwrap();
        if let Some(n) = e.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                e.remove(&self.1);
            }
        }
    }
}

pub async fn serve(me: Arc<Inner>, l: TcpListener, tls: rustls::ServerConfig) {
    let tls = tokio_rustls::TlsAcceptor::from(Arc::new(tls));
    let doors = Arc::new(Doors { all: Arc::new(Semaphore::new(64)), each: Mutex::default() });
    loop {
        let Ok((tcp, from)) = l.accept().await else {
            tokio::time::sleep(Duration::from_millis(200)).await;
            continue;
        };
        if !near(from.ip()) {
            continue;
        }
        let Some(seat) = doors.seat(from.ip()) else { continue };
        let (me, tls) = (me.clone(), tls.clone());
        tokio::spawn(async move {
            let _seat = seat;
            let _ = tcp.set_nodelay(true);
            let Ok(Ok(t)) = timeout(Duration::from_secs(10), tls.accept(tcp)).await else { return };
            let who = tls::peer(t.get_ref().1);
            let _ = hyper::server::conn::http1::Builder::new()
                .timer(TokioTimer::new())
                .header_read_timeout(Duration::from_secs(20))
                .max_buf_size(256 << 10)
                .serve_connection(TokioIo::new(t), hyper::service::service_fn(move |r| route(me.clone(), from, who, r)))
                .await;
        });
    }
}

async fn route(me: Arc<Inner>, from: SocketAddr, who: Option<Fp>, r: Request<Incoming>) -> Result<Answer, std::convert::Infallible> {
    let q = proto::query(r.uri().query());
    let what = r.uri().path().strip_prefix(API).unwrap_or("").to_string();
    Ok(match (r.method().as_str(), what.as_str()) {
        ("GET", "info") => json(200, serde_json::to_string(&me.info(None)).unwrap_or_default()),
        ("POST", "register") => {
            let Some(i) = read_note(r.into_body()).await.and_then(|b| serde_json::from_slice::<Info>(&b).ok()) else {
                return Ok(say(400, "Invalid body"));
            };
            let there = SocketAddr::new(from.ip(), i.port);
            match who {
                Some(fp) if fp != me.me.fp && i.protocol == "https" && i.port != 0 => {
                    learn(&me, fp, &i, there);
                }
                // It didn't prove who it is, so go and see.
                None if i.protocol == "https" && i.port != 0 => {
                    let me = me.clone();
                    tokio::spawn(async move { greet(&me, there, Fp::parse(&i.fingerprint)).await });
                }
                _ => {}
            }
            json(200, serde_json::to_string(&me.info(None)).unwrap_or_default())
        }
        ("POST", "prepare-upload") => receive::prepare(me, from.ip(), who, r.into_body()).await,
        ("POST", "upload") => receive::upload(me, from.ip(), who, &q, r.into_body()).await,
        ("POST", "cancel") => receive::cancelled(me, from.ip(), who, &q),
        _ => say(404, "Not found"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_neighbourhood() {
        for ip in ["192.168.1.4", "10.0.0.1", "172.20.1.1", "100.101.102.103", "169.254.1.1", "127.0.0.1"] {
            assert!(near(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "100.128.0.1", "224.0.0.167", "2001:db8::1"] {
            assert!(!near(ip.parse().unwrap()), "{ip}");
        }
    }
}
