extends Node2D

var api

func generate_color() -> void:
	modulate = Color.from_hsv(randf(),0.8,1)

func _ready() -> void:
	api = Hft.new()
	add_child(api)
	
	api.connect("controller_connected", _on_controller_connected)
	api.connect("controller_left", _on_controller_left)

func _on_controller_connected(controller_id):
	print("Controller Connected!")
	var player = preload("uid://bgrbjrglw4o3").instantiate()
	player.controller_id = controller_id
	player.api = api
	player.name = controller_id
	
	add_child(player)
	pass

func _on_controller_left(controller_id):
	get_node(controller_id).free()
	pass


func _create_room() -> void:
	var room = await api.create_room()
	$Control/Label.text = room.instance_url + "/controller/?room=" + room.room_id
	pass # Replace with function body.
