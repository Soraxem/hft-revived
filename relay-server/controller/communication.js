export class ControllerCommunication {
    constructor({ room = "default", onMessage = () => {}, onStatusChange = () => {} } = {}) {
        const protocol = window.location.protocol === "https:" ? "wss:" : "ws:";
        const roomName = new URLSearchParams(window.location.search).get("room") || room;
        const url = `${protocol}//${window.location.host}/v1/controller-ws/${encodeURIComponent(roomName)}`;

        this.onMessage = onMessage;
        this.onStatusChange = onStatusChange;
        this.socket = new WebSocket(url);

        this.socket.addEventListener("open", () => this.onStatusChange("connected"));
        this.socket.addEventListener("close", () => this.onStatusChange("disconnected"));
        this.socket.addEventListener("error", () => this.onStatusChange("error"));
        this.socket.addEventListener("message", (event) => {
            let message = event.data;
            try {
                message = JSON.parse(event.data);
            } catch {
                // Allow plain text messages as well as JSON payloads.
            }
            this.onMessage(message);
        });
    }

    send(message) {
        if (this.socket.readyState !== WebSocket.OPEN) return false;
        this.socket.send(JSON.stringify(message));
        return true;
    }

    close() {
        this.socket.close();
    }
}
