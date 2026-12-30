package com.rustypen.app

import android.util.Log
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import org.json.JSONObject
import java.io.BufferedReader
import java.io.InputStreamReader
import java.net.InetSocketAddress
import java.net.Socket
import java.net.SocketTimeoutException

class PenTcpClient(
    host: String = "127.0.0.1",
    port: Int = 47474,
    statusListener: (String) -> Unit = {}
) {
    companion object {
        private const val TAG = "RustyPenTcp"
    }

    var statusListener: (String) -> Unit = statusListener
    var monitorListener: (List<MonitorInfo>, Boolean) -> Unit = { _, _ -> }
    @Volatile
    var selectedMonitorId: Int = 0
    @Volatile
    var preserveAspect: Boolean = true
    @Volatile
    private var host: String = host
    @Volatile
    private var port: Int = port
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val outgoingEvents = Channel<PenEvent>(capacity = 256)
    private val packet = ByteArray(PenProtocol.PACKET_SIZE)
    @Volatile
    private var socket: Socket? = null
    @Volatile
    private var connected = false
    private var worker: Job? = null

    fun start() {
        if (worker?.isActive == true) return
        worker = scope.launch {
            while (isActive) {
                statusListener("Connecting")
                try {
                    Socket().use { candidate ->
                        candidate.tcpNoDelay = true
                        candidate.connect(InetSocketAddress(host, port), 1500)
                        candidate.soTimeout = 4000
                        val response = BufferedReader(
                            InputStreamReader(candidate.getInputStream(), Charsets.UTF_8)
                        ).readLine() ?: throw SocketTimeoutException(
                            "Server closed before sending its monitor list"
                        )
                        val message = JSONObject(response)
                        if (message.optString("type") != "monitors") {
                            throw IllegalStateException("Server did not provide monitor information")
                        }
                        val monitorArray = message.getJSONArray("monitors")
                        val monitors = (0 until monitorArray.length()).map { index ->
                            val monitor = monitorArray.getJSONObject(index)
                            MonitorInfo(
                                id = monitor.getInt("id"),
                                name = monitor.getString("name"),
                                x = monitor.getInt("x"),
                                y = monitor.getInt("y"),
                                width = monitor.getInt("width"),
                                height = monitor.getInt("height")
                            )
                        }
                        if (monitors.isEmpty()) {
                            throw IllegalStateException("Server reported no available monitors")
                        }
                        val preserveAspectDefault = message.optBoolean("preserve_aspect", true)
                        monitorListener(monitors, preserveAspectDefault)
                        candidate.soTimeout = 0
                        val output = candidate.getOutputStream()
                        socket = candidate
                        connected = true
                        statusListener("Connected")

                        while (isActive) {
                            val event = outgoingEvents.receive()
                            PenProtocol.encode(event, packet)
                            output.write(packet)
                        }
                    }
                } catch (error: CancellationException) {
                    throw error
                } catch (error: Exception) {
                    Log.e(TAG, "Connection failed or closed", error)
                    statusListener(
                        if (error is SocketTimeoutException) {
                            "Server update required"
                        } else {
                            "Disconnected"
                        }
                    )
                } finally {
                    connected = false
                    socket?.close()
                    socket = null
                    while (outgoingEvents.tryReceive().isSuccess) {
                        // Drop stale points instead of replaying them after reconnecting.
                    }
                }
                if (isActive) delay(500)
            }
        }
    }

    fun send(event: PenEvent) {
        if (!connected) return
        if (outgoingEvents.trySend(event).isFailure) {
            Log.w(TAG, "Dropping pen event because the outbound queue is full")
        }
    }

    fun configure(host: String, port: Int) {
        require(host.isNotBlank()) { "Host cannot be blank" }
        require(port in 1..65535) { "Port must be between 1 and 65535" }
        stop()
        this.host = host.trim()
        this.port = port
    }

    fun stop() {
        connected = false
        worker?.cancel()
        worker = null
        socket?.close()
        socket = null
        statusListener("Disconnected")
    }

    fun close() {
        stop()
        outgoingEvents.close()
        scope.cancel()
    }
}
