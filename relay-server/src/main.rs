
use rocket::tokio::sync::broadcast;

use std::sync::Mutex;

use std::collections::BTreeMap;

use rocket_ws::{Channel, Message, WebSocket};

use rocket::fs::{relative, FileServer};
use rocket::{get, post, routes, Build, Rocket, State};

use rand::Rng;


struct Room {
    // Messages to game from Controllers
    to_game: broadcast::Sender<Message>,
    // Messages to controllers from Game
    to_controllers: broadcast::Sender<Message>,
}

#[derive(Default)]
struct AppState {
    // One broadcast sender per room name.
    rooms: Mutex<BTreeMap<String, Room>>,
}

#[get("/code")]
fn generate_room_id() -> String {
    const CHARSET: &[u8] = b"ABCDEFGHIJKLMNPRSTUVWXYZ123456789";
    let mut rng = rand::thread_rng();

    (0..6)
        .map(|_| CHARSET[rng.gen_range(0..CHARSET.len())] as char)
        .collect()
}

#[get("/create-room")]
async fn create_new_room( state: &State<AppState> ) -> String {
    let mut rooms = state.rooms.lock().expect("room mutex poisoned");

    let mut room_id = generate_room_id();

    loop {
        if !rooms.contains_key(&room_id) {
            break
        }
        room_id = generate_room_id();
    }

    let (to_game, _) = broadcast::channel(16);
    let (to_controllers, _) = broadcast::channel(16);
    rooms.insert(
        room_id.clone(),
        Room {
            to_game,
            to_controllers,
        },
    );

    return room_id
}

async fn create_room( room: &str, state: &State<AppState> ) -> () {
    let mut rooms = state.rooms.lock().expect("room mutex poisoned");
    if !rooms.contains_key(room) {
        // Create the channels while holding the mutex so only one Room is
        // installed for a given name.
        let (to_game, _) = broadcast::channel(16);
        let (to_controllers, _) = broadcast::channel(16);
        rooms.insert(
            room.to_owned(),
            Room {
                to_game,
                to_controllers,
            },
        );
    }
}

#[get("/ws/game/<room>")]
async fn game_ws( ws: WebSocket, room: &str, state: &State<AppState> ) -> Channel<'static> {
    create_room(room, &state).await;

    let (to_controllers, mut to_game_rx) = {
        let rooms = state.rooms.lock().expect("room mutex poisoned");
        let room = rooms.get(room).expect("room was just created");
        (room.to_controllers.clone(), room.to_game.subscribe())
    };

    ws.channel(move |mut stream| {
        Box::pin(async move {
        use rocket::futures::{SinkExt, StreamExt};

        loop {
            rocket::tokio::select! {
                incoming = stream.next() => match incoming {
                    // A close frame belongs to this game connection; don't
                    // broadcast it and close every controller as well.
                    Some(Ok(Message::Close(_))) => break,
                    // Tungstenite queues a Pong automatically after Ping;
                    // flushing sends that response on this connection.
                    Some(Ok(Message::Ping(_))) => stream.flush().await?,
                    // Pong is connection-level traffic, so don't relay it.
                    Some(Ok(Message::Pong(_))) => {}
                    Some(Ok(message @ (Message::Text(_) | Message::Binary(_)))) => {
                        // Forward game messages to all connected controllers.
                        let _ = to_controllers.send(message);
                    }
                    // Raw frames aren't produced when reading WebSocket messages.
                    Some(Ok(Message::Frame(_))) => {}
                    Some(Err(error)) => return Err(error),
                    None => break,
                },
                outgoing = to_game_rx.recv() => match outgoing {
                    Ok(message) => stream.send(message).await?,
                    // A slow game connection can miss messages; keep receiving
                    // the newest messages from the broadcast channel.
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }

        Ok(())
        })
    })
}

#[get("/ws/controller/<room>")]
async fn controller_ws( ws: WebSocket, room: &str, state: &State<AppState> ) -> Channel<'static> {
    create_room(room, &state).await;

    let (mut to_controllers_rx, to_game) = {
        let rooms = state.rooms.lock().expect("room mutex poisoned");
        let room = rooms.get(room).expect("room was just created");
        (room.to_controllers.subscribe(), room.to_game.clone())
    };

    ws.channel(move |mut stream| {
        Box::pin(async move {
        use rocket::futures::{SinkExt, StreamExt};

        loop {
            rocket::tokio::select! {
                incoming = stream.next() => match incoming {
                    // A close frame belongs to this controller connection;
                    // don't forward it to the game connection.
                    Some(Ok(Message::Close(_))) => break,
                    // Tungstenite queues a Pong automatically after Ping;
                    // flushing sends that response on this connection.
                    Some(Ok(Message::Ping(_))) => stream.flush().await?,
                    // Pong is connection-level traffic, so don't relay it.
                    Some(Ok(Message::Pong(_))) => {}
                    Some(Ok(message @ (Message::Text(_) | Message::Binary(_)))) => {
                        // Forward controller messages to the game connection.
                        let _ = to_game.send(message);
                    }
                    // Raw frames aren't produced when reading WebSocket messages.
                    Some(Ok(Message::Frame(_))) => {}
                    Some(Err(error)) => return Err(error),
                    None => break,
                },
                outgoing = to_controllers_rx.recv() => match outgoing {
                    Ok(message) => stream.send(message).await?,
                    // A slow game connection can miss messages; keep receiving
                    // the newest messages from the broadcast channel.
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }

        Ok(())
        })
    })
}


#[rocket::main]
async fn main() -> Result<(), rocket::Error> {

    rocket::build()
        .mount("/", routes![game_ws, controller_ws, generate_room_id, create_new_room])
        .mount("/controller/", FileServer::from(relative!("controller")))
        .mount("/games/", FileServer::from(relative!("games")))
        .manage(AppState {
            rooms: Mutex::new(BTreeMap::new()) 
        })
        .launch()
        .await?;

    Ok(())
}
