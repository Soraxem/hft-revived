extends Node2D

const HORIZONTAL_SPEED = 270
const VERTICAL_SPEED = 180

@onready var animated_sprite = $AnimatedSprite2D

var api

func generate_color() -> void:
	modulate = Color.from_hsv(randf(),0.8,1)

func _ready() -> void:
	api = Hft.new()
	add_child(api)
	
	generate_color()

func _physics_process(delta: float) -> void:
	#handle_socket()
	var move_vector = api.get_joystick_vector()
	
	# Fetch direction of Movement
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
