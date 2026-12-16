package com.rustypen.app

import java.nio.ByteBuffer
import java.nio.ByteOrder

data class PenEvent(
    val timestampMs: Long,
    val x: Int,
    val y: Int,
    val pressure: Int,
    val tiltX: Int,
    val tiltY: Int,
    val buttons: Int,
    val pointerFlags: Int,
    val screenWidth: Int,
    val screenHeight: Int,
    val monitorId: Int,
    val preserveAspect: Boolean
)

data class MonitorInfo(
    val id: Int,
    val name: String,
    val x: Int,
    val y: Int,
    val width: Int,
    val height: Int
) {
    val label: String
        get() = "$name - ${width}x$height"
}

object PenProtocol {
    const val MAGIC = 0x5053
    const val VERSION = 1
    const val EVENT_PEN = 1
    const val PACKET_SIZE = 24

    fun encode(event: PenEvent, buffer: ByteArray): ByteArray {
        require(buffer.size >= PACKET_SIZE)
        val byteBuffer = ByteBuffer.wrap(buffer)
            .order(ByteOrder.LITTLE_ENDIAN)
        byteBuffer.clear()
        byteBuffer.putShort(MAGIC.toShort())
        byteBuffer.put(VERSION.toByte())
        byteBuffer.put(EVENT_PEN.toByte())
        byteBuffer.putInt((event.timestampMs and 0xFFFFFFFFL).toInt())
        byteBuffer.putShort(event.x.coerceIn(0, 65535).toShort())
        byteBuffer.putShort(event.y.coerceIn(0, 65535).toShort())
        byteBuffer.putShort(event.pressure.coerceIn(0, 4096).toShort())
        byteBuffer.put(event.tiltX.coerceIn(-90, 90).toByte())
        byteBuffer.put(event.tiltY.coerceIn(-90, 90).toByte())
        byteBuffer.put(event.buttons.toByte())
        byteBuffer.put(event.pointerFlags.toByte())
        byteBuffer.putShort(event.screenWidth.coerceIn(0, 65535).toShort())
        byteBuffer.putShort(event.screenHeight.coerceIn(0, 65535).toShort())
        val monitorSettings = event.monitorId.coerceIn(0, 0x7fff) or
            if (event.preserveAspect) 0 else 0x8000
        byteBuffer.putShort(monitorSettings.toShort())
        return buffer
    }
}
