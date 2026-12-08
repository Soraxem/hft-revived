import { ControllerCommunication } from "./communication.js";

const canvas = document.querySelector("canvas");
const context = canvas.getContext("2d");

const communication = new ControllerCommunication({
    onMessage: (message) => {
        window.dispatchEvent(new CustomEvent("controller-message", { detail: message }));
    },
    onStatusChange: (status) => {
        window.dispatchEvent(new CustomEvent("controller-connection", { detail: status }));
    },
});

let dragStart = null;
let dragEnd = null;

function resizeCanvas() {
    const { width, height } = canvas.getBoundingClientRect();
    const pixelRatio = window.devicePixelRatio || 1;

    canvas.width = Math.round(width * pixelRatio);
    canvas.height = Math.round(height * pixelRatio);
    context.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);

    // Joystick radius: 15% of the shorter screen dimension,
    // bounded between 60 and 120 CSS pixels.
    joystickSize = Math.max(60, Math.min(Math.min(width, height) * 0.15, 120));

    redrawCanvas();
}

let joystickSize;

function drawCircle() {
    context.beginPath();
    context.strokeStyle = "#0a0a0a";
    context.fillStyle = "#11111137";
    context.lineWidth = 3;
    context.arc(dragStart.x, dragStart.y, joystickSize*0.9, 0, Math.PI * 2);
    context.fill();
    context.stroke();
}

const clamp = (value, limit) => Math.max(-limit, Math.min(value, limit));

function drawInnerCircle() {

    const difference = {
        x: clamp(dragEnd.x - dragStart.x, joystickSize*0.5),
        y: clamp(dragEnd.y - dragStart.y, joystickSize*0.5),
    };

    const position = {
        x: dragStart.x + difference.x,
        y: dragStart.y + difference.y,
    };

    context.beginPath();
    context.strokeStyle = "#0a0a0a";
    context.fillStyle = "#ac3c3c";
    context.lineWidth = 3;
    context.arc(position.x, position.y, joystickSize*0.5, 0, Math.PI * 2);
    context.fill();
    context.stroke();
}

function redrawCanvas() {
    const { width, height } = canvas.getBoundingClientRect();
    context.clearRect(0, 0, width, height);

    if (!dragStart || !dragEnd) return;

    drawCircle();
    drawInnerCircle();
}

function getCanvasPoint(event) {
    const bounds = canvas.getBoundingClientRect();
    return { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
}

function sendJoystick(active) {
    const x = active ? clamp(dragEnd.x - dragStart.x, joystickSize * 0.5) / (joystickSize * 0.5) : 0;
    const y = active ? clamp(dragEnd.y - dragStart.y, joystickSize * 0.5) / (joystickSize * 0.5) : 0;
    communication.send({ type: "joystick", active, x, y });
}

canvas.addEventListener("pointerdown", (event) => {
    dragStart = getCanvasPoint(event);
    dragEnd = dragStart;
    canvas.setPointerCapture(event.pointerId);
    redrawCanvas();
    sendJoystick(true);
});

canvas.addEventListener("pointermove", (event) => {
    if (!dragStart) return;
    dragEnd = getCanvasPoint(event);
    redrawCanvas();
    sendJoystick(true);
});

function finishDrag() {
    const wasDragging = dragStart !== null;
    dragStart = null;
    dragEnd = null;
    redrawCanvas();
    if (wasDragging) sendJoystick(false);
}

canvas.addEventListener("pointerup", finishDrag);
canvas.addEventListener("pointercancel", finishDrag);
window.addEventListener("resize", resizeCanvas);

resizeCanvas();
