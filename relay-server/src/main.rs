
use rocket::tokio::sync::broadcast;

use std::sync::Mutex;

use std::collections::{ BTreeMap, BTreeSet };

use rocket_ws::{ Channel, Message, WebSocket };

use serde::{ Serialize, Deserialize };

use rand::Rng;

use serde_json::json;
use serde_json::Value;


use rocket::serde::json::Json;
use rocket::fs::{ relative, FileServer };
use rocket::{ get, post, routes, Build, Rocket, State, http::Status, response::Result as RocketResult };

/// Software configuration Values
#[derive(Deserialize)]
struct Settings {
    base_url: String,
    ws_base_url: String,
}

use config::{Config, Environment, File};
/// Fetches config files and Environemnt Variables
fn build_settings() -> Settings {
    let settings: Settings = Config::builder()
        .add_source(File::with_name("hft-revived").required(false))
        .add_source(Environment::default())
        .build().expect("Malformed Config!")
        .try_deserialize().expect("Malformed Config!");

    return settings
}


struct AppState {
    // Room ids and Rooms
    rooms: Mutex<BTreeMap<String, Room>>,
    settings: Settings,
}

#[derive(Clone, Serialize, Debug)]
enum GameMessage {
    ControllerMessage {
        controller_id: String,
        message: Value,
    },
    ControllerJoined {
        controller_id: String,
    },
    ControllerLeft {
        controller_id: String,
    },
    ControllerOverview {
        controller_ids: BTreeSet<String>,
    }
}

struct Room {
    // Messages to game from Controllers
    to_game: broadcast::Sender<GameMessage>,
    // Messages to controllers from Game
    to_controllers: broadcast::Sender<Message>,
    // List of all Controller ids
    controllers: BTreeSet<String>,
}


/// Generates a room-id consisting of 6 Random Characters
fn generate_room_id() -> String {
    const CHARSET: &[u8] = b"ABCDEFGHIJKLMNPRSTUVWXYZ123456789";
    let mut rng = rand::thread_rng();

    (0..6)
        .map(|_| CHARSET[rng.gen_range(0..CHARSET.len())] as char)
        .collect()
}

/// Room data after creating the Room
#[derive(Serialize)]
struct RoomDetails {
    room_id: String,
    instance_url: String,
    instance_ws_url: String,
}

/// Creates a Room, and returns all details
#[get("/create-room")]
async fn create_new_room( state: &State<AppState> ) -> Json<RoomDetails> {
    let mut rooms = state.rooms.lock().expect("room mutex poisoned");

    // Generate a unused room-id
    let room_id = loop {
        let id = generate_room_id();

        if !rooms.contains_key(&id) {
            break id;
        }
    };

    let (to_game, _) = broadcast::channel(64);
    let (to_controllers, _) = broadcast::channel(64);

    rooms.insert(
        room_id.clone(),
        Room {
            to_game,
            to_controllers,
            controllers: BTreeSet::new(),
        },
    );

    let instance_url = state.settings.base_url.clone();
    let instance_ws_url = state.settings.ws_base_url.clone();
    return Json( RoomDetails{ room_id, instance_url, instance_ws_url } )
}

#[get("/game-ws/<room>")]
async fn game_ws( ws: WebSocket, room: &str, state: &State<AppState> ) -> Result<Channel<'static>, Status> {

    // Check if room exists
    let mut rooms = state.rooms.lock().expect("room mutex poisoned");

    if !rooms.contains_key(room) {
        return Err(Status::NotFound);
    }

    drop(rooms);

    // Fetch the rooms brodcast channels
    let (to_controllers, mut to_game_rx) = {
        let rooms = state.rooms.lock().expect("room mutex poisoned");
        let room = rooms.get(room).expect("room existance was checked!");
        (room.to_controllers.clone(), room.to_game.subscribe())
    };

    // Start streaming
    Ok(ws.channel(move |mut stream| {
        Box::pin(async move {
        use rocket::futures::{SinkExt, StreamExt};

        loop {
            rocket::tokio::select! {

                // Handle incoming Packets
                incoming = stream.next() => match incoming {
                    // The Game disconnects
                    Some(Ok(Message::Close(_))) => break,
                    // Respond to Ping
                    Some(Ok(Message::Ping(_))) => stream.flush().await?,
                    Some(Ok(Message::Pong(_))) => {}
                    Some(Ok(message @ (Message::Text(_) | Message::Binary(_)))) => {
                        // Relay message to Controllers
                        let _ = to_controllers.send(message);
                    }
                    // Raw frames aren't produced when reading WebSocket messages.
                    Some(Ok(Message::Frame(_))) => {}
                    Some(Err(error)) => return Err(error),
                    None => break,
                },

                // Send outstanding Packets
                outgoing = to_game_rx.recv() => match outgoing {
                    Ok(message) => stream.send(Message::Text(json!(message).to_string().into())).await?,
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }

        Ok(())
        })
    }))
}


/// Generates a controller-id consisting of 8 Random Characters
fn generate_controller_id() -> String {
    const CHARSET: &[u8] = b"abcdefghijklmnopqrstuvxyz0123456789";
    let mut rng = rand::thread_rng();

    (0..8)
        .map(|_| CHARSET[rng.gen_range(0..CHARSET.len())] as char)
        .collect()
}


#[get("/controller-ws/<room>")]
async fn controller_ws( ws: WebSocket, room: &str, state: &State<AppState> ) -> Result<Channel<'static>, Status> {

    // Fetch Rooms
    let mut rooms = state.rooms.lock().expect("room mutex poisoned");

    // Check if room exists
    let Some(room_entry) = rooms.get_mut(room) else {
        return Err(Status::NotFound);
    };

    // Generate a unused controller-id
    let controller_id = loop {
        let id = generate_controller_id();

        if !room_entry.controllers.contains(&id) {
            break id;
        }
    };

    // Add controller ID to controller-list
    room_entry.controllers.insert(controller_id.clone());

    // Fetch the rooms brodcast channels
    let (mut to_controllers_rx, to_game) = {
        (room_entry.to_controllers.subscribe(), room_entry.to_game.clone())
    };

    // Explicitly drop all references to the rooms mutex, to prevent poisoning
    drop(rooms);

    let join_message = GameMessage::ControllerJoined {
        controller_id: controller_id.clone()
    };
    let _ = to_game.send(join_message);

    // Start streaming
    Ok(ws.channel(move |mut stream| {
        Box::pin(async move {
        use rocket::futures::{SinkExt, StreamExt};

        loop {
            rocket::tokio::select! {

                // handle incoming packets
                incoming = stream.next() => match incoming {
                    // Close Connection
                    Some(Ok(Message::Close(_))) => break,
                    // Respond to Ping
                    Some(Ok(Message::Ping(_))) => stream.flush().await?,
                    Some(Ok(Message::Pong(_))) => {},
                    Some(Ok(Message::Text(text))) => {

                        let message = GameMessage::ControllerMessage {
                            controller_id: controller_id.clone(),
                            message: serde_json::from_str(&text).unwrap_or_else(|_| Value::String(text.to_string()))
                        };

                        //print!("Message is: {message:?}");

                        let _ = to_game.send(message);

                    },
                    Some(Ok(Message::Binary(_))) => {}
                    // Raw frames aren't produced when reading WebSocket messages.
                    Some(Ok(Message::Frame(_))) => {}
                    Some(Err(error)) => return Err(error),
                    None => break,
                },

                // send outstanding packets
                outgoing = to_controllers_rx.recv() => match outgoing {
                    Ok(message) => stream.send(message).await?,
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }

        let left_message = GameMessage::ControllerLeft {
            controller_id
        };
        let _ = to_game.send(left_message);

        Ok(())
        })
    }))
}


#[rocket::main]
async fn main() -> Result<(), rocket::Error> {

    rocket::build()
        .mount("/v1/", routes![create_new_room, game_ws, controller_ws])
        .mount("/controller/", FileServer::from(relative!("controller")))
        .mount("/games/", FileServer::from(relative!("games")))
        .manage(AppState {
            rooms: Mutex::new(BTreeMap::new()),
            settings: build_settings(),
        })
        .launch()
        .await?;

    Ok(())
}
