class_name Hft
extends Node

const DEV_ENDPOINT := "ws://localhost:8000/"
const PROD_ENDPOINT := "wss://hft.soraxem.ch/"

var socket = WebSocketPeer.new()
var remote_joystick = { "type": "joystick", "active": false, "x": 0, "y": 0 }

func get_joystick_vector() -> Vector2:
	return Vector2(remote_joystick.get("x"), remote_joystick.get("y"))

static func api_base_url() -> String:
	return DEV_ENDPOINT if OS.has_feature("editor") else PROD_ENDPOINT

func _ready() -> void:
	socket.connect_to_url(api_base_url() + "/ws/game/default")
	print("test!")

func _physics_process(delta: float) -> void:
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

			print("Parsed JSON: ", data)
			remote_joystick = data
	elif state == WebSocketPeer.STATE_CLOSING:
		# Keep polling to achieve proper close.
		pass
	elif state == WebSocketPeer.STATE_CLOSED:
		var code = socket.get_close_code()
		var reason = socket.get_close_reason()
		print("WebSocket closed with code: %d, reason %s. Clean: %s" % [code, reason, code != -1])
		set_process(false) # Stop processing.
	pass
