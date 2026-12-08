extends Node2D

const HORIZONTAL_SPEED = 270
const VERTICAL_SPEED = 180

@onready var animated_sprite = $AnimatedSprite2D

func generate_color() -> void:
	modulate = Color.from_hsv(randf(),0.8,1)

func _ready() -> void:
	generate_color()

func _physics_process(delta: float) -> void:
	
	# Fetch direction of Movement
	var move_vector = Input.get_vector("left", "right", "up", "down")
	var speed_vector = Vector2(HORIZONTAL_SPEED, VERTICAL_SPEED)

	# Calculate movement with movement speed and delta
	var movement = move_vector * speed_vector * delta
	
	# Move
	translate(movement)
	
	# Set animation based on Vector direction
	if move_vector.y < 0:
		animated_sprite.play("walk-up")
	elif move_vector.y > 0:
		animated_sprite.play("walk-down")
	elif move_vector.x < 0:
		animated_sprite.play("walk-left")
	elif move_vector.x > 0:
		animated_sprite.play("walk-right")
	# End Animation when not walking
	else:
		animated_sprite.pause()
		animated_sprite.set_frame_and_progress(0,0)
