extends Node2D

const HORIZONTAL_SPEED = 270
const VERTICAL_SPEED = 180

@onready var animated_sprite = $AnimatedSprite2D

var socket = WebSocketPeer.new()
var remote_joystick = { "type": "joystick", "active": false, "x": 0, "y": 0 }

func generate_color() -> void:
	modulate = Color.from_hsv(randf(),0.8,1)

func _ready() -> void:
	generate_color()
	socket.connect_to_url("ws://localhost:8000/ws/game/default")
	
func handle_socket():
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

func _physics_process(delta: float) -> void:
	handle_socket()
	var move_vector = Vector2(remote_joystick.get("x"), remote_joystick.get("y"))
	
	# Fetch direction of Movement
	#var move_vector = Input.get_vector("left", "right", "up", "down")
	var speed_vector = Vector2(HORIZONTAL_SPEED, VERTICAL_SPEED)

	# Calculate movement with movement speed and delta
	var movement = move_vector * speed_vector * delta
	
	# Move
	translate(movement)
	
	# Set animation based on Vector direction
	if -move_vector.y > abs(move_vector.x)*0.75:
		animated_sprite.play("walk-up")
	elif move_vector.y > abs(move_vector.x)*0.75:
		animated_sprite.play("walk-down")
	elif move_vector.x < 0:
		animated_sprite.play("walk-left")
	elif move_vector.x > 0:
		animated_sprite.play("walk-right")
	# End Animation when not walking
	else:
		animated_sprite.pause()
		animated_sprite.set_frame_and_progress(0,0)
