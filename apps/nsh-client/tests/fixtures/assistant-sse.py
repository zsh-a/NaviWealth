"""Loopback-only model fixture for the native Personal Agent task visual."""

import json
from http.server import BaseHTTPRequestHandler, HTTPServer


def event(kind, **body):
    return f"event: {kind}\ndata: {json.dumps(dict(type=kind, **body))}\n\n"


REPLY = "".join(
    [
        event(
            "message_start",
            message=dict(
                id="task-fixture",
                type="message",
                role="assistant",
                model="task-fixture",
                content=[],
                stop_reason=None,
                usage=dict(input_tokens=12, output_tokens=0),
            ),
        ),
        event("content_block_start", index=0, content_block=dict(type="text", text="")),
        event(
            "content_block_delta",
            index=0,
            delta=dict(
                type="text_delta",
                text="Plan a quiet evening and prepare tomorrow's lunch.",
            ),
        ),
        event("content_block_stop", index=0),
        event(
            "message_delta",
            delta=dict(stop_reason="end_turn", stop_sequence=None),
            usage=dict(output_tokens=18),
        ),
        event("message_stop"),
    ]
).encode()


class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
        if self.path != "/v1/messages":
            self.send_error(404)
            return
        self.rfile.read(int(self.headers["Content-Length"]))
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Content-Length", str(len(REPLY)))
        self.end_headers()
        self.wfile.write(REPLY)


if __name__ == "__main__":
    HTTPServer(("127.0.0.1", 18799), Handler).serve_forever()
