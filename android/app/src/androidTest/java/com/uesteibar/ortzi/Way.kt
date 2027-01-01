package com.uesteibar.ortzi

import java.io.Closeable
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.Collections
import kotlin.concurrent.thread

/** A way to a gateway through this device, which a test can cut and open again. */
class Way(private val host: String, private val port: Int) : Closeable {
    private val server = ServerSocket(0, 50, InetAddress.getByName(LOOPBACK))
    private val open = Collections.synchronizedList(mutableListOf<Socket>())

    @Volatile
    private var cut = false

    val url = "http://$LOOPBACK:${server.localPort}"

    init {
        thread(isDaemon = true) {
            while (true) {
                val near = runCatching { server.accept() }.getOrNull() ?: break
                if (cut) near.close() else pass(near)
            }
        }
    }

    fun cut() {
        cut = true
        synchronized(open) {
            open.forEach { runCatching { it.close() } }
            open.clear()
        }
    }

    fun restore() {
        cut = false
    }

    override fun close() {
        cut()
        server.close()
    }

    private fun pass(near: Socket) {
        val far = runCatching { Socket(host, port) }.getOrNull() ?: return near.close()
        open.add(near)
        open.add(far)
        copy(near, far)
        copy(far, near)
    }

    private fun copy(from: Socket, to: Socket) = thread(isDaemon = true) {
        runCatching { from.getInputStream().copyTo(to.getOutputStream()) }
        runCatching { from.close() }
        runCatching { to.close() }
    }

    private companion object {
        const val LOOPBACK = "127.0.0.1"
    }
}
