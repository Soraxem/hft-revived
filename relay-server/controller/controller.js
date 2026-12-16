import { ControllerCommunication } from "./communication.js";

const canvas = document.querySelector("canvas");
const context = canvas.getContext("2d");
const active_points = new Map();

// Prevent browser gestures on the canvas
canvas.style.touchAction = "none";

const communication = new ControllerCommunication({
    onMessage: (message) => {
        window.dispatchEvent(new CustomEvent("controller-message", { detail: message }));
    },
    onStatusChange: (status) => {
        window.dispatchEvent(new CustomEvent("controller-connection", { detail: status }));
    },
});

let joystick_pointer_id = null;
let actionpad_pointer_id = null;

function resizeCanvas() {
    const { width, height } = canvas.getBoundingClientRect();
    const pixelRatio = window.devicePixelRatio || 1;

    canvas.width = Math.round(width * pixelRatio);
    canvas.height = Math.round(height * pixelRatio);
    context.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);

    // Joystick radius: 15% of the shorter screen dimension,
    // bounded between 60 and 120 CSS pixels.
    //joystickSize = Math.max(60, Math.min(Math.min(width, height) * 0.15, 120));
    joystickSize = 60;

    redrawCanvas();
}

let joystickSize;

function drawCircle() {

    const points = active_points.get(joystick_pointer_id);

    context.beginPath();
    context.strokeStyle = "#c57be8";
    context.fillStyle = "#40025d";
    context.lineWidth = 3;
    context.arc(points.start.x, points.start.y, joystickSize*0.9, 0, Math.PI * 2);
    context.fill();
    context.stroke();
}

const clamp = (value, limit) => Math.max(-limit, Math.min(value, limit));

function drawInnerCircle() {

    const points = active_points.get(joystick_pointer_id);
    const difference = subtract(points.start, points.current);
    const limited_difference = limitLength(difference.x, difference.y, joystickSize*0.5);
    const position = subtract(points.start, limited_difference);

    context.beginPath();
    context.strokeStyle = "#72c1e3";
    context.fillStyle = "#005e87";
    context.lineWidth = 3;
    context.arc(position.x, position.y, joystickSize*0.5, 0, Math.PI * 2);
    context.fill();
    context.stroke();

}

function drawActionpad() {

    const points = active_points.get(actionpad_pointer_id);

    context.strokeStyle = "#c57be8";
    context.lineWidth = 3;

    context.beginPath();
    context.fillStyle = "#96008e";
    context.arc(points.start.x, points.start.y, joystickSize*0.3, 0, Math.PI*2);
    context.fill();
    context.stroke();

    context.beginPath();
    context.fillStyle = "#870000";
    context.arc(points.start.x, points.start.y, joystickSize*0.9, rad(0-30), rad(0+30));
    context.arc(points.start.x, points.start.y, joystickSize*0.5, rad(0+30), rad(0-30), true);
    context.arc(points.start.x, points.start.y, joystickSize*0.9, rad(0-30), rad(0+30));
    context.fill();
    context.stroke();

    context.beginPath();
    context.fillStyle = "#248700";
    context.arc(points.start.x, points.start.y, joystickSize*0.9, rad(90-30), rad(90+30));
    context.arc(points.start.x, points.start.y, joystickSize*0.5, rad(90+30), rad(90-30), true);
    context.arc(points.start.x, points.start.y, joystickSize*0.9, rad(90-30), rad(90+30));
    context.fill();
    context.stroke();

    context.beginPath();
    context.fillStyle = "#000087";
    context.arc(points.start.x, points.start.y, joystickSize*0.9, rad(180-30), rad(180+30));
    context.arc(points.start.x, points.start.y, joystickSize*0.5, rad(180+30), rad(180-30), true);
    context.arc(points.start.x, points.start.y, joystickSize*0.9, rad(180-30), rad(180+30));
    context.fill();
    context.stroke();

    context.beginPath();
    context.fillStyle = "#aaac00";
    context.arc(points.start.x, points.start.y, joystickSize*0.9, rad(270-30), rad(270+30));
    context.arc(points.start.x, points.start.y, joystickSize*0.5, rad(270+30), rad(270-30), true);
    context.arc(points.start.x, points.start.y, joystickSize*0.9, rad(270-30), rad(270+30));
    context.fill();
    context.stroke();
}

function redrawCanvas() {
    const { width, height } = canvas.getBoundingClientRect();
    context.clearRect(0, 0, width, height);

    drawLines();

    drawSeperation();
    drawBorder();

    if (joystick_pointer_id !== null) {
        drawCircle();
        drawInnerCircle();
        sendJoystick();
    }

    if (actionpad_pointer_id !== null) {
        drawActionpad();
    }
    
}

function drawSeperation() {
    const { width, height } = canvas.getBoundingClientRect();

    context.strokeStyle = "#c57be8";
    context.lineWidth = 3;
    context.beginPath();
    context.moveTo(width/2, 10);
    context.lineTo(width/2, height-10);
    context.stroke();
}

function drawBorder() {
    const { width, height } = canvas.getBoundingClientRect();

    context.strokeStyle = "#c57be8";
    context.lineWidth = 3;
    context.beginPath();
    context.moveTo(0 + joystickSize, 0 + joystickSize);
    context.lineTo(0 + joystickSize, height - joystickSize);
    context.lineTo(width - joystickSize, height - joystickSize);
    context.lineTo(width - joystickSize, 0 + joystickSize);
    context.lineTo(0 + joystickSize, 0 + joystickSize);
    context.stroke();
}

const add = (a, b) => ({ x: a.x + b.x, y: a.y + b.y });
const subtract = (a, b) => ({ x: a.x - b.x, y: a.y - b.y });
const scale = (v, n) => ({ x: v.x * n, y: v.y * n });
const scaleDown = (v, n) => ({ x: v.x / n, y: v.y / n });
const length = v => Math.hypot(v.x, v.y);
const alpha = v => Math.asin(v.x/length(v))
const beta = v => Math.acos(v.y/length(v))

const rad = deg => deg * (Math.PI / 180);
const deg = rad => rad / (Math.PI / 180);

function limitLength(x, y, maxLength = 1) {
  const length = Math.hypot(x, y);

  if (length > maxLength) {
    const scale = maxLength / length;
    return { x: x * scale, y: y * scale };
  }

  return { x, y };
}

function drawLines() {

    active_points.forEach(drag => {

        let difference = subtract(drag.start,  drag.current)
        let normalized_difference = limitLength(difference.x, difference.y, joystickSize)

        let new_current = subtract(drag.start, normalized_difference)

        context.beginPath();
        context.moveTo(drag.start.x, drag.start.y);
        context.lineTo(new_current.x, new_current.y);
        context.stroke();
    });
}

// Converts CSS-pixels to canvas Pixels
function getCanvasPoint(event) {
    const bounds = canvas.getBoundingClientRect();
    return { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
}

function sendJoystick() {
    let vector = {x: 0, y: 0};
    if (joystick_pointer_id !== null) {
        const points = active_points.get(joystick_pointer_id);
        const difference = subtract(points.start, points.current);
        const limited_difference = limitLength(difference.x, difference.y, joystickSize*0.5);
        vector = scaleDown(limited_difference, joystickSize*0.5);
        
    }
    console.log(vector);
    communication.send({ type: "joystick", x: vector.x , y: vector.y });
}

function sendActionpad() {
    const points = active_points.get(actionpad_pointer_id);
    const difference = subtract(points.start, points.current);
    const drag_length = length(difference);

    if (drag_length < joystickSize*0.3) {
        console.log("middle");
        communication.send({ type: "action", action: "middle" });
    }

    if (drag_length > joystickSize*0.5) {
        if (deg(beta(difference)) > 150) {
            console.log("down");
            communication.send({ type: "action", action: "down" });
        }
        if (deg(beta(difference)) < 30) {
            console.log("up");
            communication.send({ type: "action", action: "up" });
        }
        if (deg(alpha(difference)) > 60) {
            console.log("left");
            communication.send({ type: "action", action: "left" });
        }
        if (deg(alpha(difference)) < -60) {
            console.log("right");
            communication.send({ type: "action", action: "right" });
        }
    }
}

canvas.addEventListener("pointerdown", (event) => {
    const { width, height } = canvas.getBoundingClientRect();
    let position = getCanvasPoint(event);

    canvas.setPointerCapture(event.pointerId);

    active_points.set(event.pointerId, {
        start: position,
        current: position, 
    });

    if (joystick_pointer_id == null && position.x > width/2) {
        joystick_pointer_id = event.pointerId;
    }
    if (actionpad_pointer_id == null && position.x < width/2) {
        actionpad_pointer_id = event.pointerId;
    }

    redrawCanvas();
});

canvas.addEventListener("pointermove", (event) => {

    if (active_points.has(event.pointerId)) {
        const pointer = active_points.get(event.pointerId);
        pointer.current = getCanvasPoint(event);
    }

    redrawCanvas();
});

function finishDrag(event) {

    if (actionpad_pointer_id == event.pointerId) {
        sendActionpad();
        actionpad_pointer_id = null;
    }

    if (joystick_pointer_id == event.pointerId) {
        joystick_pointer_id = null;
        sendJoystick();
    }

    active_points.delete(event.pointerId);

    redrawCanvas();
}

canvas.addEventListener("pointerup", finishDrag);
canvas.addEventListener("pointercancel", finishDrag);
window.addEventListener("resize", resizeCanvas);

resizeCanvas();
