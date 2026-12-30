package com.rustypen.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import org.json.JSONArray
import org.json.JSONObject

class PenService : Service() {
    companion object {
        const val ACTION_START = "com.rustypen.app.START"
        const val ACTION_STOP = "com.rustypen.app.STOP"
        const val ACTION_STATUS = "com.rustypen.app.STATUS"
        const val ACTION_MONITORS = "com.rustypen.app.MONITORS"
        const val EXTRA_STATUS = "status"
        const val EXTRA_MONITORS = "monitors"
        val tcpClient = PenTcpClient()
    }

    object PenStatusBroadcaster {
        @Volatile
        var status = "Disconnected"
        @Volatile
        var monitors: List<MonitorInfo> = emptyList()
        @Volatile
        var serverPreserveAspectDefault = true
        var receiver: ((String) -> Unit)? = null

        fun publish(context: Context, status: String) {
            this.status = status
            context.sendBroadcast(Intent(ACTION_STATUS).apply {
                setPackage(context.packageName)
                putExtra(EXTRA_STATUS, status)
            })
            receiver?.invoke(status)
        }

        fun publishMonitors(
            context: Context,
            monitors: List<MonitorInfo>,
            preserveAspect: Boolean
        ) {
            this.monitors = monitors
            serverPreserveAspectDefault = preserveAspect
            val monitorJson = JSONArray()
            monitors.forEach { monitor ->
                monitorJson.put(
                    JSONObject()
                        .put("id", monitor.id)
                        .put("name", monitor.name)
                        .put("x", monitor.x)
                        .put("y", monitor.y)
                        .put("width", monitor.width)
                        .put("height", monitor.height)
                )
            }
            context.sendBroadcast(Intent(ACTION_MONITORS).apply {
                setPackage(context.packageName)
                putExtra(EXTRA_MONITORS, monitorJson.toString())
                putExtra("preserve_aspect", preserveAspect)
            })
        }
    }

    private val configurationReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            android.util.Log.i("RustyPen", "Screen configuration changed")
        }
    }

    override fun onCreate() {
        super.onCreate()
        tcpClient.statusListener = { status ->
            PenStatusBroadcaster.publish(this, status)
            getSystemService(NotificationManager::class.java).notify(
                1,
                notification("SPenServer $status")
            )
        }
        tcpClient.monitorListener = { monitors, preserveAspect ->
            PenStatusBroadcaster.publishMonitors(this, monitors, preserveAspect)
        }
        createNotificationChannel()
        val filter = IntentFilter(Intent.ACTION_CONFIGURATION_CHANGED)
        registerReceiver(configurationReceiver, filter)
        startForeground(1, notification("SPenServer disconnected"))
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_START -> tcpClient.start()
            ACTION_STOP -> tcpClient.stop()
        }
        return START_STICKY
    }

    override fun onDestroy() {
        tcpClient.stop()
        unregisterReceiver(configurationReceiver)
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val manager = getSystemService(NotificationManager::class.java)
            manager.createNotificationChannel(
                NotificationChannel(
                    "rustypen",
                    "SPenServer connection",
                    NotificationManager.IMPORTANCE_LOW
                )
            )
        }
    }

    private fun notification(status: String): Notification =
        NotificationCompat.Builder(this, "rustypen")
            .setSmallIcon(android.R.drawable.ic_menu_edit)
            .setContentTitle(status)
            .setContentText("USB ADB reverse: 127.0.0.1:47474")
            .setOngoing(true)
            .build()
}
