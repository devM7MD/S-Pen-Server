package com.rustypen.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.widget.AdapterView
import android.widget.ArrayAdapter
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.PopupWindow
import android.widget.RadioButton
import android.widget.RadioGroup
import android.widget.Spinner
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import org.json.JSONArray
import org.json.JSONObject

class MainActivity : AppCompatActivity() {
    private var connectionStatus = "Disconnected"
    private var updatingMonitors = false
    private var serverPreserveAspectDefault = true
    private var monitors: List<MonitorInfo> = emptyList()
    private lateinit var monitorAdapter: ArrayAdapter<String>
    private lateinit var hostInput: EditText
    private lateinit var portInput: EditText
    private lateinit var connectButton: Button
    private lateinit var connectionPanel: LinearLayout
    private lateinit var settingsButton: StylusPassThroughImageButton
    private var popupStatus: TextView? = null
    private var settingsPopup: PopupWindow? = null

    private val statusReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            when (intent?.action) {
                PenService.ACTION_STATUS -> {
                    updateStatus(intent.getStringExtra(PenService.EXTRA_STATUS) ?: "Disconnected")
                }
                PenService.ACTION_MONITORS -> {
                    val json = intent.getStringExtra(PenService.EXTRA_MONITORS) ?: "{}"
                    updateServerInfo(
                        parseServerInfo(json),
                        intent.getBooleanExtra("preserve_aspect", true)
                    )
                }
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            window.insetsController?.hide(
                WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars()
            )
            window.insetsController?.systemBarsBehavior =
                WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility =
                View.SYSTEM_UI_FLAG_FULLSCREEN or
                    View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
        }
        window.statusBarColor = Color.rgb(18, 18, 20)
        window.navigationBarColor = Color.rgb(18, 18, 20)

        val root = findViewById<View>(R.id.root)
        root.background = NoiseTexture.newDrawable()
        findViewById<PenView>(R.id.penView).apply {
            background = NoiseTexture.newDrawable()
            tcpClient = PenService.tcpClient
        }

        val preferences = getSharedPreferences("rustypen", MODE_PRIVATE)
        hostInput = findViewById(R.id.hostInput)
        portInput = findViewById(R.id.portInput)
        hostInput.setText(preferences.getString("host", "127.0.0.1"))
        portInput.setText(preferences.getString("port", "47474"))
        connectButton = findViewById(R.id.connectButton)
        connectionPanel = findViewById(R.id.connectionPanel)
        settingsButton = findViewById(R.id.settingsButton)
        settingsButton.setOnClickListener { showSettingsPopup() }

        monitorAdapter = ArrayAdapter(
            this,
            android.R.layout.simple_spinner_item,
            mutableListOf("Waiting for server")
        ).apply {
            setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item)
        }
        monitorAdapter.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item)
        PenService.tcpClient.selectedMonitorId =
            preferences.getInt("monitor_id", 0)
        PenService.tcpClient.preserveAspect =
            if (preferences.contains("preserve_aspect")) {
                preferences.getBoolean("preserve_aspect", true)
            } else {
                serverPreserveAspectDefault
            }

        connectButton.setOnClickListener {
            if (connectionStatus == "Connecting") {
                PenService.tcpClient.stop()
            } else {
                connect()
            }
        }
        updateStatus(PenService.PenStatusBroadcaster.status)
        updateServerInfo(
            PenService.PenStatusBroadcaster.monitors,
            PenService.PenStatusBroadcaster.serverPreserveAspectDefault
        )

        root.setOnApplyWindowInsetsListener { _, insets ->
            val safeTop = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                insets.displayCutout?.safeInsetTop ?: 0
            } else {
                0
            }
            val params = settingsButton.layoutParams as android.widget.FrameLayout.LayoutParams
            params.topMargin = dp(16) + safeTop
            params.marginEnd = dp(16)
            settingsButton.layoutParams = params
            insets
        }
    }

    override fun onStart() {
        super.onStart()
        val filter = IntentFilter().apply {
            addAction(PenService.ACTION_STATUS)
            addAction(PenService.ACTION_MONITORS)
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            registerReceiver(statusReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            registerReceiver(statusReceiver, filter)
        }
        updateStatus(PenService.PenStatusBroadcaster.status)
        updateServerInfo(
            PenService.PenStatusBroadcaster.monitors,
            PenService.PenStatusBroadcaster.serverPreserveAspectDefault
        )
    }

    override fun onStop() {
        settingsPopup?.dismiss()
        unregisterReceiver(statusReceiver)
        super.onStop()
    }

    private fun connect() {
        val host = hostInput.text?.toString()?.trim().orEmpty()
        val port = portInput.text?.toString()?.toIntOrNull()
        if (host.isBlank()) {
            hostInput.error = "Enter a host"
            return
        }
        if (port == null || port !in 1..65535) {
            portInput.error = "Enter a port from 1 to 65535"
            return
        }

        getSharedPreferences("rustypen", MODE_PRIVATE).edit()
            .putString("host", host)
            .putString("port", port.toString())
            .apply()
        PenService.tcpClient.configure(host, port)
        PenService.tcpClient.preserveAspect =
            if (getSharedPreferences("rustypen", MODE_PRIVATE).contains("preserve_aspect")) {
                getSharedPreferences("rustypen", MODE_PRIVATE)
                    .getBoolean("preserve_aspect", true)
            } else {
                serverPreserveAspectDefault
            }

        val serviceIntent = Intent(this, PenService::class.java)
            .setAction(PenService.ACTION_START)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            startForegroundService(serviceIntent)
        } else {
            startService(serviceIntent)
        }
        updateStatus("Connecting")
    }

    private fun updateStatus(status: String) {
        connectionStatus = status
        val connected = status == "Connected"
        if (!connected) settingsPopup?.dismiss()
        connectionPanel.visibility = if (connected) View.GONE else View.VISIBLE
        settingsButton.visibility = if (connected) View.VISIBLE else View.GONE
        connectButton.text = if (status == "Connecting") "Cancel" else "Connect"

        val color = when (status) {
            "Connected" -> Color.rgb(76, 175, 80)
            "Connecting" -> Color.rgb(158, 158, 158)
            else -> Color.rgb(239, 83, 80)
        }
        findViewById<TextView>(R.id.statusText).apply {
            text = status
            setTextColor(color)
        }

        val host = hostInput.text?.toString()?.trim().orEmpty().ifBlank { "127.0.0.1" }
        val port = portInput.text?.toString()?.trim().orEmpty().ifBlank { "47474" }
        popupStatus?.apply {
            text = if (connected) "Connected to $host:$port" else status
            setTextColor(color)
        }
    }

    private fun updateServerInfo(available: List<MonitorInfo>, preserveAspectDefault: Boolean) {
        monitors = available
        serverPreserveAspectDefault = preserveAspectDefault
        val preferences = getSharedPreferences("rustypen", MODE_PRIVATE)
        if (!preferences.contains("preserve_aspect")) {
            PenService.tcpClient.preserveAspect = preserveAspectDefault
        }

        updatingMonitors = true
        monitorAdapter.clear()
        if (monitors.isEmpty()) {
            monitorAdapter.add("Waiting for server")
            updatingMonitors = false
            return
        }
        monitorAdapter.addAll(monitors.map { it.label })
        val selectedId = preferences.getInt("monitor_id", monitors.first().id)
        val selectedPosition = monitors.indexOfFirst { it.id == selectedId }
            .takeIf { it >= 0 } ?: 0
        val selectedMonitor = monitors[selectedPosition]
        PenService.tcpClient.selectedMonitorId = selectedMonitor.id
        preferences.edit().putInt("monitor_id", selectedMonitor.id).apply()
        monitorAdapter.notifyDataSetChanged()
        popupStatus?.post {
            val spinner = (settingsPopup?.contentView as? LinearLayout)
                ?.findViewWithTag<Spinner>("monitor-spinner")
            spinner?.setSelection(selectedPosition, false)
        }
        updatingMonitors = false
    }

    private fun showSettingsPopup() {
        settingsPopup?.dismiss()
        val panel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(12), dp(16), dp(12))
            background = GradientDrawable().apply {
                setColor(Color.rgb(30, 30, 34))
                cornerRadius = dp(14).toFloat()
            }
        }

        popupStatus = TextView(this).apply {
            textSize = 14f
            setTextColor(Color.rgb(76, 175, 80))
            setPadding(0, 0, 0, dp(8))
        }
        panel.addView(popupStatus)

        panel.addView(TextView(this).apply {
            text = "Target monitor"
            textSize = 13f
            setTextColor(Color.rgb(224, 224, 224))
        })
        val monitorSpinner = Spinner(this).apply {
            tag = "monitor-spinner"
            adapter = monitorAdapter
            setPopupBackgroundDrawable(ColorDrawable(Color.rgb(42, 42, 46)))
            onItemSelectedListener = object : AdapterView.OnItemSelectedListener {
                override fun onItemSelected(
                    parent: AdapterView<*>?,
                    view: View?,
                    position: Int,
                    id: Long
                ) {
                    if (updatingMonitors || position !in monitors.indices) return
                    val monitor = monitors[position]
                    PenService.tcpClient.selectedMonitorId = monitor.id
                    getSharedPreferences("rustypen", MODE_PRIVATE).edit()
                        .putInt("monitor_id", monitor.id)
                        .apply()
                }

                override fun onNothingSelected(parent: AdapterView<*>?) = Unit
            }
        }
        val selectedPosition = monitors.indexOfFirst {
            it.id == PenService.tcpClient.selectedMonitorId
        }.takeIf { it >= 0 } ?: 0
        monitorSpinner.setSelection(selectedPosition, false)
        panel.addView(monitorSpinner)

        panel.addView(TextView(this).apply {
            text = "Mapping"
            textSize = 13f
            setTextColor(Color.rgb(224, 224, 224))
            setPadding(0, dp(10), 0, 0)
        })
        val mappingGroup = RadioGroup(this).apply {
            orientation = RadioGroup.VERTICAL
        }
        val preserveRadio = RadioButton(this).apply {
            id = View.generateViewId()
            text = "Preserve proportions"
            setTextColor(Color.rgb(224, 224, 224))
        }
        val stretchRadio = RadioButton(this).apply {
            id = View.generateViewId()
            text = "Stretch to fill"
            setTextColor(Color.rgb(224, 224, 224))
        }
        mappingGroup.addView(preserveRadio)
        mappingGroup.addView(stretchRadio)
        preserveRadio.isChecked = PenService.tcpClient.preserveAspect
        stretchRadio.isChecked = !PenService.tcpClient.preserveAspect
        mappingGroup.setOnCheckedChangeListener { _, checkedId ->
            val preserveAspect = checkedId == preserveRadio.id
            PenService.tcpClient.preserveAspect = preserveAspect
            getSharedPreferences("rustypen", MODE_PRIVATE).edit()
                .putBoolean("preserve_aspect", preserveAspect)
                .apply()
        }
        panel.addView(mappingGroup)

        val disconnectButton = Button(this).apply {
            text = "Disconnect"
            setTextColor(Color.rgb(224, 224, 224))
            setBackgroundResource(R.drawable.bg_button_dark)
            setOnClickListener {
                PenService.tcpClient.stop()
                settingsPopup?.dismiss()
            }
        }
        panel.addView(disconnectButton)

        val popup = PopupWindow(
            panel,
            dp(280),
            android.view.ViewGroup.LayoutParams.WRAP_CONTENT,
            true
        ).apply {
            setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
            elevation = dp(12).toFloat()
            isOutsideTouchable = true
            setOnDismissListener { popupStatus = null }
        }
        settingsPopup = popup
        updateStatus(connectionStatus)
        val safeTop = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            window.decorView.rootWindowInsets?.displayCutout?.safeInsetTop ?: 0
        } else {
            0
        }
        popup.showAtLocation(
            findViewById(R.id.root),
            Gravity.TOP or Gravity.END,
            dp(16),
            safeTop + dp(72)
        )
    }

    private fun parseServerInfo(json: String): List<MonitorInfo> {
        val array = JSONArray(json)
        return (0 until array.length()).map { index ->
            val monitor = array.getJSONObject(index)
            MonitorInfo(
                id = monitor.getInt("id"),
                name = monitor.getString("name"),
                x = monitor.getInt("x"),
                y = monitor.getInt("y"),
                width = monitor.getInt("width"),
                height = monitor.getInt("height")
            )
        }
    }

    private fun dp(value: Int): Int =
        (value * resources.displayMetrics.density).toInt()
}
