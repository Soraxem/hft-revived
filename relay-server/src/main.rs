
use rocket::tokio::sync::broadcast;

use std::sync::Mutex;

use std::collections::BTreeMap;

use rocket_ws::{ Channel, Message, WebSocket };

use serde::{ Serialize, Deserialize };



use rocket::serde::json::Json;
use rocket::fs::{ relative, FileServer };
use rocket::{ get, post, routes, Build, Rocket, State, http::Status, response::Result as RocketResult };

/// Software configuration Values
#[derive(Deserialize)]
struct Settings {
    base_url: String,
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

struct Room {
    // Messages to game from Controllers
    to_game: broadcast::Sender<Message>,
    // Messages to controllers from Game
    to_controllers: broadcast::Sender<Message>,
}

use rand::Rng;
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
}

/// Creates a Room, and returns all details
#[get("/create-room")]
async fn create_new_room( state: &State<AppState> ) -> Json<RoomDetails> {
    let mut rooms = state.rooms.lock().expect("room mutex poisoned");

    let mut room_id = generate_room_id();

    loop {
        if !rooms.contains_key(&room_id) {
            break
        }
        room_id = generate_room_id();
    }

    let (to_game, _) = broadcast::channel(64);
    let (to_controllers, _) = broadcast::channel(64);
    rooms.insert(
        room_id.clone(),
        Room {
            to_game,
            to_controllers,
        },
    );

    let instance_url = state.settings.base_url.clone();

    return Json( RoomDetails{ room_id, instance_url } )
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
                    Ok(message) => stream.send(message).await?,
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }

        Ok(())
        })
    }))
}

#[get("/controller-ws/<room>")]
async fn controller_ws( ws: WebSocket, room: &str, state: &State<AppState> ) -> Result<Channel<'static>, Status> {
    //create_room(room, &state).await;

    // Check if room exists
    let mut rooms = state.rooms.lock().expect("room mutex poisoned");

    if !rooms.contains_key(room) {
        return Err(Status::NotFound);
    }

    drop(rooms);

    // Fetch the rooms brodcast channels
    let (mut to_controllers_rx, to_game) = {
        let rooms = state.rooms.lock().expect("room mutex poisoned");
        let room = rooms.get(room).expect("room was just created");
        (room.to_controllers.subscribe(), room.to_game.clone())
    };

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
                    Some(Ok(Message::Pong(_))) => {}
                    Some(Ok(message @ (Message::Text(_) | Message::Binary(_)))) => {
                        // Relay message to game
                        let _ = to_game.send(message);
                    }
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
