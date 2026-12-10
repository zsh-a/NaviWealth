package com.naviwealth.app

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.bluetooth.*
import android.bluetooth.le.*
import android.content.*
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Base64
import com.longbridge.nsh.NshHostReply
import com.longbridge.nsh.NshView
import java.util.ArrayDeque
import java.util.UUID

/** Foreground-only BLE transport for reviewed profiles. Device protocols belong to extensions. */
@SuppressLint("MissingPermission") // Every operation and callback rechecks permission; races fail closed.
internal class BleBridge(private val activity: Activity, private val nsh: NshView) {
    companion object {
        private const val PERMISSION_REQUEST = 4207
        private val CCCD = UUID.fromString("00002902-0000-1000-8000-00805f9b34fb")
    }
    private val main = Handler(Looper.getMainLooper())
    private val gate = BleSessionGate()
    private var scanStarted = 0L
    private var scanTrace: String? = null
    private var scanReceived = 0
    private var scanMatches = 0
    private var connectStarted = 0L
    private var connectTrace: String? = null
    private var writeStarted = 0L
    private var notificationCount = 0
    private var transportToken: String? = null
    private var foreground = true
    private var destroyed = false
    private var scanner: BluetoothLeScanner? = null
    private var scanCallback: ScanCallback? = null
    private var scanSession: String? = null
    private var scanDeadline: Runnable? = null
    private var connectDeadline: Runnable? = null
    private var writeDeadline: Runnable? = null
    private var gatt: BluetoothGatt? = null
    private var writeCharacteristic: BluetoothGattCharacteristic? = null
    private var ready = false
    private var connectReply: NshHostReply? = null
    private data class PendingPermission(val session: String, val trace: String, val reply: NshHostReply, val action: () -> Unit)
    private var permission: PendingPermission? = null
    private var permissionInFlight = false
    private data class Write(val bytes: ByteArray, val reply: NshHostReply)
    private val writes = ArrayDeque<Write>()
    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action == BluetoothAdapter.ACTION_STATE_CHANGED &&
                intent.getIntExtra(BluetoothAdapter.EXTRA_STATE, BluetoothAdapter.ERROR) != BluetoothAdapter.STATE_ON) {
                val scanning = scanSession
                stopScan("bluetooth_off")
                if (scanning != null) error(scanning, "bluetooth_off")
                closeConnection("bluetooth_off")
                cancelPermission("bluetooth_off")
            }
        }
    }

    init {
        val filter = IntentFilter(BluetoothAdapter.ACTION_STATE_CHANGED)
        if (Build.VERSION.SDK_INT >= 33) activity.registerReceiver(receiver, filter, Context.RECEIVER_EXPORTED)
        else activity.registerReceiver(receiver, filter)
        handle("ble.bind") { data, reply ->
            val token = data["transportToken"] as? String ?: throw IllegalArgumentException()
            require(transportToken == null && token.length == 32 && token.all { it in "0123456789abcdef" })
            transportToken = token
            reply.resolve(mapOf("bound" to true))
        }
        handle("ble.status") { _, reply ->
            val adapter = adapter()
            val granted = permissionsGranted()
            reply.resolve(mapOf("available" to (adapter != null && activity.packageManager.hasSystemFeature(PackageManager.FEATURE_BLUETOOTH_LE)), "enabled" to (granted && adapter?.isEnabled == true),
                "permissionGranted" to granted, "requiresPermission" to !granted))
        }
        handle("ble.scan.start") { data, reply ->
            val id = session(data)
            val profile = BleProfile.parse(data)
            val trace = hostTrace(data)
            withPermission(id, trace, reply) { startScan(id, trace, profile, timeout(data, 10000, 30000), reply) }
        }
        handle("ble.scan.stop") { data, reply ->
            val id = session(data)
            if (scanSession == id) stopScan("cancelled")
            if (permission?.session == id) cancelPermission("cancelled")
            reply.resolve(mapOf("stopped" to true))
        }
        handle("ble.connect") { data, reply ->
            val id = session(data)
            val address = data["address"] as? String ?: throw IllegalArgumentException()
            require(BluetoothAdapter.checkBluetoothAddress(address))
            val profile = BleProfile.parse(data)
            val trace = hostTrace(data)
            withPermission(id, trace, reply) { connect(id, trace, profile, address, reply) }
        }
        handle("ble.disconnect") { data, reply ->
            val id = session(data)
            if (scanSession == id) stopScan("cancelled")
            if (permission?.session == id) cancelPermission("cancelled")
            if (gate.sessionId == id) closeConnection("cancelled")
            reply.resolve(mapOf("disconnected" to true))
        }
        handle("ble.write") { data, reply ->
            val id = session(data)
            require(id == gate.sessionId && ready && permissionsGranted())
            val encoded = data["dataBase64"] as? String ?: throw IllegalArgumentException()
            require(encoded.length <= 684)
            val bytes = Base64.decode(encoded, Base64.NO_WRAP)
            // The feature owns framing; the GATT write is not automatically fragmented.
            require(bytes.size in 1..512)
            if (writes.size >= 16) {
                record("operation.finished", "failed", "ble.write_queue_full", connectTrace)
                reply.reject("write_queue_full"); return@handle
            }
            writes.addLast(Write(bytes, reply))
            if (writes.size == 1) writeNext()
        }
    }

    private fun handle(name: String, operation: (Map<*, *>, NshHostReply) -> Unit) {
        nsh.handle(name) { raw, reply ->
            if (destroyed) { reply.reject("host_destroyed"); return@handle }
            var trace: String? = null
            try {
                val data = (raw as? Map<*, *>) ?: emptyMap<String, Any>()
                if (name != "ble.bind" && (transportToken == null || data["transportToken"] != transportToken)) {
                    reply.reject("invalid_transport"); return@handle
                }
                trace = (data["diagnosticTraceId"] as? String)?.takeIf(DiagnosticVocabulary::validTrace)
                operation(data, reply)
            } catch (_: SecurityException) {
                record("host.rejected", "failed", "permission_denied", trace)
                reply.reject("permission_denied"); closeConnection("permission_denied")
            } catch (_: IllegalArgumentException) {
                record("host.rejected", "failed", "ble.invalid_request", trace)
                reply.reject("invalid_request")
            } catch (_: Exception) {
                record("host.rejected", "failed", "ble.bluetooth_unavailable", trace)
                reply.reject("bluetooth_unavailable"); closeConnection("bluetooth_unavailable")
            }
        }
    }
    private fun session(data: Map<*, *>): String {
        val id = data["sessionId"] as? String ?: throw IllegalArgumentException()
        require(id.length in 1..96 && id.all { it.isLetterOrDigit() || it in "-_:" })
        return id
    }
    private fun timeout(data: Map<*, *>, fallback: Int, maximum: Int): Long =
        ((data["timeoutMs"] as? Number)?.toInt() ?: fallback).coerceIn(1000, maximum).toLong()
    private fun adapter(): BluetoothAdapter? = activity.getSystemService(BluetoothManager::class.java)?.adapter
    private fun requiredPermissions(): Array<String> {
        if (Build.VERSION.SDK_INT < 31) return arrayOf(Manifest.permission.ACCESS_FINE_LOCATION)
        val bluetooth = arrayOf(Manifest.permission.BLUETOOTH_SCAN, Manifest.permission.BLUETOOTH_CONNECT)
        return bluetooth + arrayOf(Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION)
    }
    private fun permissionsGranted(): Boolean = requiredPermissions().all { activity.checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }
    private fun withPermission(id: String, trace: String, reply: NshHostReply, action: () -> Unit) {
        if (!foreground) {
            record("permission.checked", "cancelled", "ble.app_background", trace)
            reply.reject("app_background"); return
        }
        if (permissionsGranted()) {
            record("permission.checked", "success", null, trace)
            action(); return
        }
        if (permissionInFlight) {
            record("permission.checked", "skipped", "ble.permission_pending", trace)
            reply.reject("permission_pending"); return
        }
        permission = PendingPermission(id, trace, reply, action)
        permissionInFlight = true
        record("permission.requested", "started", null, trace)
        try { activity.requestPermissions(requiredPermissions(), PERMISSION_REQUEST) }
        catch (_: Exception) {
            permissionInFlight = false
            permission = null
            record("permission.checked", "failed", "permission_denied", trace)
            reply.reject("permission_denied")
        }
    }
    fun onPermissionResult(code: Int) {
        if (code != PERMISSION_REQUEST) return
        permissionInFlight = false
        val pending = permission ?: return
        permission = null
        if (!foreground || destroyed) {
            record("permission.checked", "cancelled", "ble.app_background", pending.trace)
            pending.reply.reject("app_background")
        } else if (!permissionsGranted()) {
            record("permission.checked", "failed", "permission_denied", pending.trace)
            pending.reply.reject("permission_denied")
        } else {
            record("permission.checked", "success", null, pending.trace)
            try { pending.action() } catch (_: Exception) {
                record("operation.finished", "failed", "ble.bluetooth_unavailable", pending.trace)
                pending.reply.reject("bluetooth_unavailable")
            }
        }
    }
    private fun cancelPermission(reason: String) {
        permission?.let {
            record("permission.checked", terminalOutcome(reason), "ble.$reason", it.trace)
            it.reply.reject(reason)
        }
        permission = null
    }
    fun onForeground() { foreground = true }
    fun onBackground() {
        foreground = false
        stopScan("app_background")
        cancelPermission("app_background")
        closeConnection("app_background")
    }
    fun destroy() {
        if (destroyed) return
        onBackground()
        destroyed = true
        main.removeCallbacksAndMessages(null)
        activity.unregisterReceiver(receiver)
        transportToken = null
        for (name in listOf("ble.bind", "ble.status", "ble.scan.start", "ble.scan.stop", "ble.connect", "ble.disconnect", "ble.write")) nsh.handle(name, null)
    }
    private fun send(name: String, id: String, data: Map<String, Any>) {
        if (!destroyed) nsh.send(name, data + ("sessionId" to id))
    }
    /** Rust supplies this random trace only after validating the leased operation. */
    private fun hostTrace(data: Map<*, *>): String =
        (data["diagnosticTraceId"] as? String)?.takeIf(DiagnosticVocabulary::validTrace) ?: Diagnostics.newTrace()

    private fun elapsed(start: Long): Long = (SystemClock.elapsedRealtime() - start).coerceIn(0L, 86_400_000L)

    private fun record(event: String, outcome: String, reason: String?, traceId: String?, duration: Long? = null, count: Int? = null) {
        Diagnostics.record(activity, "ble", event, outcome, reason, traceId, duration, count)
    }

    private fun recordConnection(event: String, outcome: String, reason: String? = null, count: Int? = null) {
        record(event, outcome, reason, connectTrace, elapsed(connectStarted), count)
    }

    private fun terminalOutcome(reason: String): String = when (reason) {
        "scan_timeout" -> "success"
        "cancelled", "replaced", "app_background" -> "cancelled"
        else -> "failed"
    }
    private fun error(id: String, code: String) { send("ble.error", id, mapOf("code" to code, "message" to code)) }
    private fun startScan(id: String, trace: String, profile: BleProfile, duration: Long, reply: NshHostReply) {
        stopScan("replaced")
        closeConnection("replaced")
        val adapter = adapter()
        if (adapter == null || !adapter.isEnabled) {
            record("scan.finished", "failed", "ble.bluetooth_off", trace)
            reply.reject("bluetooth_off"); return
        }
        val current = adapter.bluetoothLeScanner ?: run {
            record("scan.finished", "failed", "ble.bluetooth_unavailable", trace)
            reply.reject("bluetooth_unavailable"); return
        }
        val seen = mutableSetOf<String>()
        val callback = object : ScanCallback() {
            override fun onScanResult(callbackType: Int, result: ScanResult) {
                main.post {
                    if (destroyed || scanCallback !== this || scanSession != id || !foreground) return@post
                    try {
                        if (!permissionsGranted()) { stopScan("permission_denied"); error(id, "permission_denied"); return@post }
                        if (scanReceived < 1_000_000) scanReceived++
                        val name = result.scanRecord?.deviceName?.takeIf { it.isNotBlank() }
                            ?: result.device.name.orEmpty()
                        // Some devices omit service UUIDs; reviewed name prefixes are alternative discovery evidence.
                        val record = result.scanRecord
                        val services = record?.serviceUuids?.map { it.uuid.toString() } ?: emptyList()
                        if (scanReceived == 1) record("scan.first_result", "received", null, trace, elapsed(scanStarted))
                        if (!profile.matches(name, services)) return@post
                        val manufacturerData = mutableMapOf<String, String>()
                        record?.manufacturerSpecificData?.let { data ->
                            for (i in 0 until minOf(data.size(), 32)) {
                                val bytes = data.valueAt(i)
                                if (bytes.size <= 512) manufacturerData[data.keyAt(i).toString()] = Base64.encodeToString(bytes, Base64.NO_WRAP)
                            }
                        }
                        val serviceData = record?.serviceData?.entries?.filter { it.value.size <= 512 }?.take(32)?.associate {
                            it.key.uuid.toString() to Base64.encodeToString(it.value, Base64.NO_WRAP)
                        } ?: emptyMap()
                        val address = result.device.address
                        if (seen.size >= 64 || !seen.add(address)) return@post
                        scanMatches = seen.size
                        if (seen.size == 1) record("scan.first_match", "success", null, trace, elapsed(scanStarted))
                        send("ble.device", id, mapOf("address" to address, "name" to name.take(80), "rssi" to result.rssi,
                            "manufacturerData" to manufacturerData, "serviceUuids" to services.take(32), "serviceData" to serviceData))
                    } catch (_: SecurityException) { stopScan("permission_denied"); error(id, "permission_denied") }
                }
            }
            override fun onScanFailed(errorCode: Int) { main.post {
                if (scanCallback === this && scanSession == id) { stopScan("scan_failed"); error(id, "scan_failed") }
            } }
        }
        scanSession = id; scanner = current; scanCallback = callback
        scanStarted = SystemClock.elapsedRealtime()
        scanTrace = trace; scanReceived = 0; scanMatches = 0
        record("scan.started", "started", null, trace)
        try { current.startScan(null, ScanSettings.Builder().setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY).build(), callback) }
        catch (_: Exception) { stopScan("scan_failed"); reply.reject("scan_failed"); return }
        scanDeadline = Runnable {
            if (scanSession == id && scanCallback === callback) {
                stopScan("scan_timeout")
                send("ble.connection", id, mapOf("state" to "scan_stopped", "reason" to "scan_timeout"))
            }
        }.also { main.postDelayed(it, duration) }
        reply.resolve(mapOf("started" to true))
    }
    private fun stopScan(reason: String) {
        scanDeadline?.let { main.removeCallbacks(it) }; scanDeadline = null
        val current = scanner; val callback = scanCallback
        scanTrace?.let { trace ->
            val duration = elapsed(scanStarted)
            record("scan.received", "success", null, trace, duration, scanReceived)
            record("scan.finished", terminalOutcome(reason), "ble.$reason", trace, duration, scanMatches)
        }
        scanTrace = null
        scanner = null; scanCallback = null; scanSession = null
        if (current != null && callback != null) try { current.stopScan(callback) } catch (_: Exception) { /* permission may have been revoked */ }
    }
    private fun connect(id: String, trace: String, profile: BleProfile, address: String, reply: NshHostReply) {
        stopScan("replaced"); closeConnection("replaced")
        val adapter = adapter()
        if (adapter == null || !adapter.isEnabled) {
            record("connection.closed", "failed", "ble.bluetooth_off", trace)
            reply.reject("bluetooth_off"); return
        }
        val token = gate.begin(id)
        connectStarted = SystemClock.elapsedRealtime()
        connectTrace = trace
        notificationCount = 0
        recordConnection("operation.started", "started", "ble.connect")
        connectReply = reply
        send("ble.connection", id, mapOf("state" to "connecting"))
        val callback = object : BluetoothGattCallback() {
            private fun post(current: BluetoothGatt, operation: () -> Unit) { main.post {
                if (!destroyed && foreground && gate.accepts(id, token) && gatt === current) {
                    try {
                        if (!permissionsGranted()) { closeConnection("permission_denied"); return@post }
                        operation()
                    } catch (_: SecurityException) { closeConnection("permission_denied") }
                    catch (_: Exception) { closeConnection("gatt_failed") }
                }
            } }
            override fun onConnectionStateChange(current: BluetoothGatt, status: Int, state: Int) = post(current) {
                if (status != BluetoothGatt.GATT_SUCCESS) {
                    recordConnection("connection.gatt", "failed", "ble.gatt_failed")
                    closeConnection("disconnected")
                } else if (state == BluetoothProfile.STATE_DISCONNECTED) {
                    closeConnection("disconnected")
                } else if (state == BluetoothProfile.STATE_CONNECTED) {
                    recordConnection("connection.gatt", "success")
                    if (!current.discoverServices()) closeConnection("service_discovery_failed")
                }
            }
            override fun onServicesDiscovered(current: BluetoothGatt, status: Int) = post(current) {
                if (status != BluetoothGatt.GATT_SUCCESS) { closeConnection("service_discovery_failed"); return@post }
                recordConnection("connection.services", "success")
                val service = current.getService(profile.service)
                val write = service?.getCharacteristic(profile.write)
                val notify = service?.getCharacteristic(profile.notify)
                val descriptor = notify?.getDescriptor(CCCD)
                if (write == null || notify == null || descriptor == null ||
                    write.properties and (BluetoothGattCharacteristic.PROPERTY_WRITE or BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE) == 0 ||
                    notify.properties and (BluetoothGattCharacteristic.PROPERTY_NOTIFY or BluetoothGattCharacteristic.PROPERTY_INDICATE) == 0) {
                    closeConnection("unsupported_profile"); return@post
                }
                writeCharacteristic = write
                if (!current.setCharacteristicNotification(notify, true)) { closeConnection("notify_failed"); return@post }
                val value = if (notify.properties and BluetoothGattCharacteristic.PROPERTY_NOTIFY != 0)
                    BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE else BluetoothGattDescriptor.ENABLE_INDICATION_VALUE
                if (!writeDescriptor(current, descriptor, value)) closeConnection("notify_failed")
            }
            override fun onDescriptorWrite(current: BluetoothGatt, descriptor: BluetoothGattDescriptor, status: Int) = post(current) {
                if (descriptor.uuid != CCCD || descriptor.characteristic.uuid != profile.notify || descriptor.characteristic.service.uuid != profile.service || ready) return@post
                if (status != BluetoothGatt.GATT_SUCCESS) { closeConnection("notify_failed"); return@post }
                recordConnection("connection.subscribed", "success")
                ready = true
                connectDeadline?.let { main.removeCallbacks(it) }; connectDeadline = null
                connectReply?.resolve(mapOf("connected" to true)); connectReply = null
                send("ble.connection", id, mapOf("state" to "ready"))
            }
            @Suppress("DEPRECATION")
            @Deprecated("Pre-Android 13 notification callback")
            override fun onCharacteristicChanged(current: BluetoothGatt, characteristic: BluetoothGattCharacteristic) {
                if (Build.VERSION.SDK_INT < 33) notification(current, characteristic, characteristic.value?.clone() ?: byteArrayOf())
            }
            override fun onCharacteristicChanged(current: BluetoothGatt, characteristic: BluetoothGattCharacteristic, value: ByteArray) = notification(current, characteristic, value.clone())
            private fun notification(current: BluetoothGatt, characteristic: BluetoothGattCharacteristic, bytes: ByteArray) = post(current) {
                if (ready && characteristic.uuid == profile.notify && characteristic.service.uuid == profile.service && bytes.size in 1..512) {
                    if (notificationCount < 1_000_000) notificationCount++
                    if (notificationCount == 1) recordConnection("connection.first_notification", "received", count = 1)
                    send("ble.notification", id, mapOf("dataBase64" to Base64.encodeToString(bytes, Base64.NO_WRAP),
                        "serviceUuid" to profile.service.toString(), "characteristicUuid" to profile.notify.toString()))
                }
            }
            override fun onCharacteristicWrite(current: BluetoothGatt, characteristic: BluetoothGattCharacteristic, status: Int) = post(current) {
                if (characteristic.uuid != profile.write || characteristic.service.uuid != profile.service || writes.isEmpty()) return@post
                record("operation.finished", if (status == BluetoothGatt.GATT_SUCCESS) "success" else "failed",
                    if (status == BluetoothGatt.GATT_SUCCESS) "ble.write" else "ble.write_failed", connectTrace,
                    elapsed(writeStarted))
                writeDeadline?.let { main.removeCallbacks(it) }; writeDeadline = null
                if (status != BluetoothGatt.GATT_SUCCESS) { closeConnection("write_failed"); return@post }
                writes.removeFirst().reply.resolve(mapOf("written" to true))
                writeNext()
            }
        }
        try { gatt = adapter.getRemoteDevice(address).connectGatt(activity, false, callback, BluetoothDevice.TRANSPORT_LE) }
        catch (_: Exception) { closeConnection("connect_failed"); return }
        if (gatt == null) { closeConnection("connect_failed"); return }
        connectDeadline = Runnable { if (gate.accepts(id, token) && !ready) closeConnection("connect_timeout") }
            .also { main.postDelayed(it, 20000) }
    }
    private fun writeNext() {
        if (writes.isEmpty()) return
        val current = gatt ?: return
        val characteristic = writeCharacteristic ?: return
        val item = writes.first
        val type = if (characteristic.properties and BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE != 0)
            BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE else BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT
        writeStarted = SystemClock.elapsedRealtime()
        record("operation.started", "started", if (type == BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE)
            "ble.write_no_response" else "ble.write_default", connectTrace)
        if (!writeCharacteristic(current, characteristic, item.bytes, type)) { closeConnection("write_failed"); return }
        writeDeadline = Runnable { closeConnection("write_timeout") }.also { main.postDelayed(it, 8000) }
    }
    private fun closeConnection(reason: String) {
        val id = gate.sessionId
        if (id != null) recordConnection("connection.closed", terminalOutcome(reason), "ble.$reason", notificationCount)
        connectTrace = null
        gate.invalidate()
        ready = false
        connectDeadline?.let { main.removeCallbacks(it) }; connectDeadline = null
        writeDeadline?.let { main.removeCallbacks(it) }; writeDeadline = null
        connectReply?.reject(reason); connectReply = null
        while (writes.isNotEmpty()) writes.removeFirst().reply.reject(reason)
        val current = gatt; gatt = null; writeCharacteristic = null
        if (current != null) {
            try { current.disconnect() } catch (_: Exception) { /* permission may have been revoked */ }
            try { current.close() } catch (_: Exception) { /* platform cleanup must not crash on revocation */ }
        }
        if (id != null) send("ble.connection", id, mapOf("state" to "disconnected", "reason" to reason))
    }
    @Suppress("DEPRECATION")
    private fun writeDescriptor(current: BluetoothGatt, descriptor: BluetoothGattDescriptor, bytes: ByteArray): Boolean =
        if (Build.VERSION.SDK_INT >= 33) current.writeDescriptor(descriptor, bytes) == BluetoothStatusCodes.SUCCESS
        else { descriptor.value = bytes; current.writeDescriptor(descriptor) }
    @Suppress("DEPRECATION")
    private fun writeCharacteristic(current: BluetoothGatt, characteristic: BluetoothGattCharacteristic, bytes: ByteArray, type: Int): Boolean =
        if (Build.VERSION.SDK_INT >= 33) current.writeCharacteristic(characteristic, bytes, type) == BluetoothStatusCodes.SUCCESS
        else { characteristic.writeType = type; characteristic.value = bytes; current.writeCharacteristic(characteristic) }
}
