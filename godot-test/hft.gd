class_name Hft
extends Node

const DEV_ENDPOINT := "http://localhost:8000"
const PROD_ENDPOINT := "https://hft.soraxem.ch"

var socket
var remote_joystick = { "type": "joystick", "active": false, "x": 0, "y": 0 }
var remote_joysticks: Dictionary[String, Vector2] = {}
var remote_actions: Dictionary[String, Array] = {}

signal controller_connected(controller_id)
signal controller_left(controller_id)

func get_input_vector(id: String) -> Vector2:
	return remote_joysticks[id]

func get_pressed_actions(id: String) -> Array:
	var action_qeue = remote_actions[id]
	remote_actions[id] = []
	return action_qeue

func fetch_json(url: String) -> Variant:
	var http := HTTPRequest.new()
	add_child(http)

	var err := http.request(url)
	if err != OK:
		http.queue_free()
		push_error("Could not start HTTP request: %s" % err)
		return null

	var response: Array = await http.request_completed
	http.queue_free()

	var result: int = response[0]
	var status_code: int = response[1]
	var body: PackedByteArray = response[3]

	if result != HTTPRequest.RESULT_SUCCESS:
		push_error("HTTP request failed (result %s)" % result)
		return null

	if status_code < 200 or status_code >= 300:
		push_error("Server returned HTTP status %s" % status_code)
		return null

	var data: Variant = JSON.parse_string(body.get_string_from_utf8())
	if data == null:
		push_error("Response wasn't valid JSON")
		return null

	return data

func get_joystick_vector() -> Vector2:
	return Vector2(remote_joystick.get("x"), remote_joystick.get("y"))

static func rest_api_url() -> String:
	#return PROD_ENDPOINT
	return DEV_ENDPOINT

static func ws_api_url() -> String:
	return DEV_ENDPOINT if OS.has_feature("editor") else PROD_ENDPOINT

class RoomDetails:
	var room_id
	var instance_url
	var instance_ws_url

var room

func create_room() -> RoomDetails:
	var response = await fetch_json(rest_api_url() + "/v1/create-room")
	var return_value = RoomDetails.new()
	return_value.room_id = response.get("room_id")
	return_value.instance_url = response.get("instance_url")
	return_value.instance_ws_url = response.get("instance_ws_url")
	
	socket = WebSocketPeer.new()
	socket.connect_to_url(return_value.instance_ws_url + "/v1/game-ws/" + return_value.room_id)
	
	return return_value

func _ready() -> void:
	#room = await create_room()
	#print(room.instance_url + "/r/" + room.room_id)
	pass
	
	
func _physics_process(delta: float) -> void:
	if socket:
		socket.poll()
		var state = socket.get_ready_state()
		if state == WebSocketPeer.STATE_OPEN:
			while socket.get_available_packet_count():
				var packet: PackedByteArray = socket.get_packet()
				var text := packet.get_string_from_utf8()
				var data = JSON.parse_string(text)

				if data == null:
					push_warning("Invalid JSON packet: " + text)
					continue

				#print("Parsed JSON: ", data)
				handle_data(data)
				#remote_joystick = data
				#remote_joysticks[data.get("controller_id")] = data
		elif state == WebSocketPeer.STATE_CLOSING:
			# Keep polling to achieve proper close.
			pass
		elif state == WebSocketPeer.STATE_CLOSED:
			var code = socket.get_close_code()
			var reason = socket.get_close_reason()
			print("WebSocket closed with code: %d, reason %s. Clean: %s" % [code, reason, code != -1])
			set_process(false) # Stop processing.
	pass

func handle_data(data) -> void:
	if data.has("ControllerMessage"):
		var content = data.get("ControllerMessage")
		var id = content.get("controller_id")
		var message = content.get("message")
		
		if message.get("type") == "joystick":
			var joy_vector = Vector2(-message.get("x"), -message.get("y"))
			joy_vector.limit_length()
			remote_joysticks[id] = joy_vector
			pass
		if message.get("type") == "action":
			var action = message.get("action")
			remote_actions[id].append(action)
			#print(action)
			pass
		#print(message)
		
	elif data.has("ControllerJoined"):
		var content = data.get("ControllerJoined")
		var id = content.get("controller_id")
		remote_joysticks[id] = Vector2(0,0)
		remote_actions[id] = []
		controller_connected.emit(id)
		
	elif data.has("ControllerLeft"):
		var content = data.get("ControllerLeft")
		var id = content.get("controller_id")
		controller_left.emit(id)
		remote_joysticks.erase(id)
		remote_actions.erase(id)
