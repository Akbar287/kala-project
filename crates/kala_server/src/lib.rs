//! Server bermain bersama (`NET-2`, `NET-6`): menerima WebSocket dan meneruskan isinya ke `kala_net`.
//!
//! Tidak ada simulasi, akun, atau basis data di sini. Nama, alamat, dan ruang hanya ada di memori selama
//! dipakai. TLS diurus proxy di depannya (`TEK-21`).

mod gate;
mod hall;

pub use hall::Hall;

use axum::Router;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::serve::ListenerExt;
use kala_data::GameData;
use kala_net::{Ask, Bucket, COPY_PART, Catalog, Down, Refusal, Rules, Tell, Up};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout, timeout_at};

/// Pesan pertama harus datang secepat ini.
const GREETING: Duration = Duration::from_secs(10);
/// Penerima yang tidak mengambil satu pesan pun selama ini dianggap putus.
const PATIENCE: Duration = Duration::from_secs(20);
/// Halaman lobi mengirim denyut jauh lebih sering dari ini.
const LOBBY_IDLE: Duration = Duration::from_secs(75);
/// Pesan lobi terbesar, dan lajunya tiap detik.
const LOBBY_MESSAGE: usize = 2 * 1024;
const LOBBY_RATE: u32 = 20;
/// Potongan salinan keadaan beserta kepalanya.
const MATCH_MESSAGE: usize = COPY_PART + 1024;
/// Pesan laga dari satu pemain, dan milidetiknya. Yang menyusul satu jam sekaligus pun jauh di bawah ini.
const MATCH_RATE: (u32, u64) = (10_000, 10_000);

/// Aturan laga bersama yang ikut dikompilasi, jadi selalu cocok dengan kode ini.
#[must_use]
pub fn rules() -> Rules {
    ron::from_str(include_str!("../../../assets/data/online.ron")).expect("diperiksa `cargo xtask data`")
}

/// `data` adalah data permainan yang juga dimuat pemain, untuk daftar bangsa, peta, dan tingkat bot. `speed`
/// mempercepat jamnya untuk pengujian.
#[must_use]
pub fn hall(data: &GameData, speed: u32) -> Arc<Hall> {
    Arc::new(Hall::new(rules(), Catalog::of(data), speed))
}

/// Melayani sampai program dihentikan.
pub async fn serve(listener: TcpListener, hall: Arc<Hall>) -> std::io::Result<()> {
    let router = Router::new()
        .route("/ws/lobby", get(lobby))
        .route("/ws/match", get(play))
        .route("/health", get(health))
        .with_state(hall);
    // Giliran kecil-kecil harus langsung berangkat, bukan ditampung dulu.
    let listener = listener.tap_io(|stream| drop(stream.set_nodelay(true)));
    axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>()).await
}

async fn health(State(hall): State<Arc<Hall>>) -> Response {
    let [rooms, matches, lines] = hall.count();
    let body = format!("{{\"rooms\":{rooms},\"matches\":{matches},\"connections\":{lines}}}\n");
    ([("content-type", "application/json")], body).into_response()
}

async fn lobby(
    State(hall): State<Arc<Hall>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    let Some(pass) = hall.admit(gate::address(&headers, peer.ip()), &headers) else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    upgrade.max_message_size(LOBBY_MESSAGE).max_frame_size(LOBBY_MESSAGE).on_upgrade(move |mut socket| async move {
        let Some(Message::Text(text)) = first(&mut socket).await else { return };
        let (line, out) = mpsc::channel(hall::QUEUE);
        let entered = match serde_json::from_str::<Ask>(&text) {
            Ok(_) if !pass.may_enter(&hall) => Err(Refusal::Busy),
            Ok(ask) => hall.enter(ask, line, pass.address),
            Err(_) => Err(Refusal::Strange),
        };
        let entered = match entered {
            Ok(entered) => entered,
            Err(why) => return farewell(socket, hall::text(&Tell::Refused { why })).await,
        };
        let mut rate = Bucket::new(LOBBY_RATE, 1000, hall.now());
        pump(socket, out, LOBBY_IDLE, |message| {
            let Message::Text(text) = message else { return matches!(message, Message::Ping(_) | Message::Pong(_)) };
            let ask = serde_json::from_str::<Ask>(&text).ok().filter(|_| rate.take(hall.now()));
            ask.is_some_and(|ask| hall.ask(&entered, ask))
        })
        .await;
        hall.part(&entered);
    })
}

async fn play(
    State(hall): State<Arc<Hall>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    let Some(pass) = hall.admit(gate::address(&headers, peer.ip()), &headers) else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    upgrade.max_message_size(MATCH_MESSAGE).max_frame_size(MATCH_MESSAGE).on_upgrade(move |mut socket| async move {
        let _pass = pass;
        let Some(Message::Binary(bytes)) = first(&mut socket).await else { return };
        let (line, out) = mpsc::channel(hall::QUEUE);
        let seated = Up::decode(&bytes).ok_or(Refusal::Strange).and_then(|hello| hall.sit(&hello, line));
        let seated = match seated {
            Ok(seated) => seated,
            // Terlalu sering menyambung ulang. Halamannya mencoba lagi sendiri, jadi pemainnya tidak perlu tahu.
            Err(Refusal::Busy) => return,
            Err(why) => return farewell(socket, Message::Binary(Down::Refused(why).encode().into())).await,
        };
        let mut rate = Bucket::new(MATCH_RATE.0, MATCH_RATE.1, hall.now());
        // Yang diam terlalu lama sudah diurus ruangnya sendiri.
        pump(socket, out, 10 * LOBBY_IDLE, |message| match message {
            _ if !rate.take(hall.now()) => false,
            Message::Binary(bytes) => decode(&bytes).is_some_and(|up| hall.hear(&seated, up)),
            Message::Ping(_) | Message::Pong(_) => true,
            Message::Text(_) | Message::Close(_) => false,
        })
        .await;
        hall.rise(&seated);
    })
}

fn decode(bytes: &Bytes) -> Option<Up> {
    Up::decode(bytes)
}

async fn first(socket: &mut WebSocket) -> Option<Message> {
    timeout(GREETING, socket.recv()).await.ok()??.ok()
}

async fn farewell(mut socket: WebSocket, message: Message) {
    let goodbye = async {
        socket.send(message).await?;
        socket.send(Message::Close(None)).await
    };
    // Kalau tidak sampai, sambungannya memang sudah putus.
    let _ = timeout(PATIENCE, goodbye).await;
}

/// Mengantar pesan dua arah sampai salah satu pihak selesai. Berhenti juga kalau `out` ditutup.
async fn pump(
    mut socket: WebSocket,
    mut out: mpsc::Receiver<Message>,
    idle: Duration,
    mut hear: impl FnMut(Message) -> bool,
) {
    let mut deadline = Instant::now() + idle;
    loop {
        tokio::select! {
            outgoing = out.recv() => {
                let Some(message) = outgoing else {
                    let _ = timeout(PATIENCE, socket.send(Message::Close(None))).await;
                    return;
                };
                if !matches!(timeout(PATIENCE, socket.send(message)).await, Ok(Ok(()))) {
                    return;
                }
            }
            incoming = timeout_at(deadline, socket.recv()) => {
                let Ok(Some(Ok(message))) = incoming else { return };
                deadline = Instant::now() + idle;
                if !hear(message) {
                    return;
                }
            }
        }
    }
}
