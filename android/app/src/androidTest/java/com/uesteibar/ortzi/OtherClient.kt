package com.uesteibar.ortzi

import java.io.DataInputStream
import java.net.Socket
import java.net.URI
import java.util.UUID
import org.json.JSONObject

/**
 * Another client of a rig gateway, as its terminal app is one. It puts [held] messages into the
 * queue of a session that has a turn running.
 */
fun fillQueue(url: String, token: String, session: String, profile: String, held: Int) {
    val gateway = URI(url)
    Socket(gateway.host, gateway.port).use { socket ->
        socket.soTimeout = 15_000
        val input = DataInputStream(socket.getInputStream().buffered())
        val output = socket.getOutputStream()
        output.write(
            ("GET /api/ws?token=$token HTTP/1.1\r\nHost: ${gateway.authority}\r\n" +
                "Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\n" +
                "Sec-WebSocket-Key: b3J0emktcmlnLXRlc3Qtaw==\r\n\r\n").toByteArray(),
        )
        // The answer's head ends at an empty line.
        var head = ""
        while (!head.endsWith("\r\n\r\n")) head += input.readByte().toInt().toChar()
        check(head.startsWith("HTTP/1.1 101")) { "The gateway did not take another client: $head" }

        var last = 0
        fun call(method: String, params: JSONObject): JSONObject {
            val id = ++last
            val request = JSONObject()
                .put("jsonrpc", "2.0")
                .put("id", id)
                .put("method", method)
                .put("params", params)
                .toString()
                .toByteArray()
            // One text frame, masked as a client's must be, here with zeros.
            check(request.size < 0x10000)
            output.write(
                byteArrayOf(
                    0x81.toByte(),
                    (0x80 or 126).toByte(),
                    (request.size shr 8).toByte(),
                    request.size.toByte(),
                    0, 0, 0, 0,
                ) + request,
            )
            while (true) {
                input.readByte()
                val size = when (val short = input.readUnsignedByte()) {
                    126 -> input.readUnsignedShort()
                    127 -> input.readLong().toInt()
                    else -> short
                }
                val said = ByteArray(size).also { input.readFully(it) }
                val answer = runCatching { JSONObject(String(said)) }.getOrNull()
                if (answer?.optInt("id") != id) continue
                check(!answer.has("error")) { "$method: ${answer.get("error")}" }
                return answer.getJSONObject("result")
            }
        }

        val live = call(
            "session.resume",
            JSONObject().put("profile", profile).put("session_id", session).put("omit_messages", true),
        )
        repeat(held) { n ->
            call(
                "prompt.submit",
                JSONObject()
                    .put("profile", profile)
                    .put("session_id", live.getString("session_id"))
                    .put("text", "[[say Held $n.]]")
                    .put("submission_id", UUID.randomUUID().toString().replace("-", ""))
                    .put("queued", true),
            )
        }
    }
}
