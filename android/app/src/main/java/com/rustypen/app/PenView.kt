package com.rustypen.app

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.os.SystemClock
import android.util.AttributeSet
import android.util.Log
import android.view.MotionEvent
import android.view.View
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

class PenView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null
) : View(context, attrs) {
    var tcpClient: PenTcpClient? = null
    private val startTime = SystemClock.uptimeMillis()
    private var lastTimestampMs = -1L
    private var realPixelWidth = 0
    private var realPixelHeight = 0

    /** Real pixel dimensions of this view (not density-independent). */
    private fun updateRealDimensions() {
        val metrics = context.resources.displayMetrics
        realPixelWidth = metrics.widthPixels.coerceAtLeast(1)
        realPixelHeight = metrics.heightPixels.coerceAtLeast(1)
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        updateRealDimensions()
    }

    private val inkPaint = Paint().apply {
        color = 0xFF202020.toInt()
        strokeWidth = 5f
        isAntiAlias = true
        style = Paint.Style.STROKE
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        val action = event.actionMasked
        val pointerIndex = event.actionIndex
        if (event.getToolType(pointerIndex) != MotionEvent.TOOL_TYPE_STYLUS) {
            return true
        }

        for (historicalIndex in 0 until event.historySize) {
            sendPoint(
                event,
                pointerIndex,
                event.getHistoricalX(pointerIndex, historicalIndex),
                event.getHistoricalY(pointerIndex, historicalIndex),
                event.getHistoricalPressure(pointerIndex, historicalIndex),
                event.getHistoricalAxisValue(
                    MotionEvent.AXIS_TILT,
                    pointerIndex,
                    historicalIndex
                ),
                event.getHistoricalAxisValue(
                    MotionEvent.AXIS_ORIENTATION,
                    pointerIndex,
                    historicalIndex
                ),
                action,
                event.getHistoricalEventTime(historicalIndex)
            )
        }

        sendPoint(
            event,
            pointerIndex,
            event.getX(pointerIndex),
            event.getY(pointerIndex),
            event.getPressure(pointerIndex),
            event.getAxisValue(MotionEvent.AXIS_TILT, pointerIndex),
            event.getAxisValue(MotionEvent.AXIS_ORIENTATION, pointerIndex),
            action,
            event.eventTime
        )
        return true
    }

    override fun onHoverEvent(event: MotionEvent): Boolean {
        // Hover is dispatched via dispatchHoverEvent -> onHoverEvent; it never
        // travels through dispatchTouchEvent/onTouchEvent. The default View
        // implementation only consumes hover for clickable views, so a plain
        // View must handle it explicitly or the event is silently dropped.
        val action = event.actionMasked
        val pointerIndex = event.actionIndex

        for (historicalIndex in 0 until event.historySize) {
            sendPoint(
                event,
                pointerIndex,
                event.getHistoricalX(pointerIndex, historicalIndex),
                event.getHistoricalY(pointerIndex, historicalIndex),
                event.getHistoricalPressure(pointerIndex, historicalIndex),
                event.getHistoricalAxisValue(
                    MotionEvent.AXIS_TILT,
                    pointerIndex,
                    historicalIndex
                ),
                event.getHistoricalAxisValue(
                    MotionEvent.AXIS_ORIENTATION,
                    pointerIndex,
                    historicalIndex
                ),
                action,
                event.getHistoricalEventTime(historicalIndex)
            )
        }

        if (action != MotionEvent.ACTION_HOVER_MOVE) {
            Log.d(
                "RustyPen",
                "hover ${if (action == MotionEvent.ACTION_HOVER_ENTER) "enter" else "exit"} " +
                    "tool=${event.getToolType(pointerIndex)} " +
                    "x=${event.getX(pointerIndex)} y=${event.getY(pointerIndex)}"
            )
        }

        sendPoint(
            event,
            pointerIndex,
            event.getX(pointerIndex),
            event.getY(pointerIndex),
            event.getPressure(pointerIndex),
            event.getAxisValue(MotionEvent.AXIS_TILT, pointerIndex),
            event.getAxisValue(MotionEvent.AXIS_ORIENTATION, pointerIndex),
            action,
            event.eventTime
        )
        // Consume so the framework tracks this view as the hover target.
        return true
    }

    private fun sendPoint(
        event: MotionEvent,
        pointerIndex: Int,
        x: Float,
        y: Float,
        pressure: Float,
        tiltRadians: Float,
        orientationRadians: Float,
        action: Int,
        sampleUptimeMs: Long
    ) {
        val tiltX = (tiltRadians * cos(orientationRadians.toDouble()).toFloat() * 180f / PI.toFloat())
            .toInt().coerceIn(-90, 90)
        val tiltY = (tiltRadians * sin(orientationRadians.toDouble()).toFloat() * 180f / PI.toFloat())
            .toInt().coerceIn(-90, 90)

        val inRange = action != MotionEvent.ACTION_HOVER_EXIT
        val contact = action == MotionEvent.ACTION_DOWN ||
            action == MotionEvent.ACTION_MOVE
        val down = action == MotionEvent.ACTION_DOWN
        val up = action == MotionEvent.ACTION_UP
        val flags =
            (if (inRange) 1 else 0) or
                (if (contact) 2 else 0) or
                (if (down) 4 else 0) or
                (if (up) 8 else 0)

        var buttons = 0
        if (event.buttonState and MotionEvent.BUTTON_STYLUS_PRIMARY != 0) buttons = buttons or 1
        if (event.buttonState and MotionEvent.BUTTON_STYLUS_SECONDARY != 0) buttons = buttons or 2

        val rw = realPixelWidth.coerceAtLeast(1)
        val rh = realPixelHeight.coerceAtLeast(1)
        tcpClient?.send(
            PenEvent(
                timestampMs = nextTimestamp(sampleUptimeMs),
                x = x.toInt().coerceIn(0, rw),
                y = y.toInt().coerceIn(0, rh),
                pressure = (pressure * 4096f).toInt().coerceIn(0, 4096),
                tiltX = tiltX,
                tiltY = tiltY,
                buttons = buttons,
                pointerFlags = flags,
                screenWidth = rw,
                screenHeight = rh,
                monitorId = tcpClient?.selectedMonitorId ?: 0,
                preserveAspect = tcpClient?.preserveAspect ?: true
            )
        )
    }

    private fun nextTimestamp(sampleUptimeMs: Long): Long {
        val elapsed = (sampleUptimeMs - startTime).coerceAtLeast(0)
        val monotonic = maxOf(elapsed, lastTimestampMs + 1)
        lastTimestampMs = monotonic
        return monotonic and 0xFFFFFFFFL
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
    }
}
