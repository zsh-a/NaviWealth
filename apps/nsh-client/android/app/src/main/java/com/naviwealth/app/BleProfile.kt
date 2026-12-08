package com.naviwealth.app

import java.util.UUID

/** GATT identities supplied by the native reviewed feature lease. */
internal data class BleProfile(
    val service: UUID,
    val write: UUID,
    val notify: UUID,
    val namePrefixes: List<String>,
) {
    fun matches(name: String, advertisedServices: List<String>): Boolean =
        service.toString() in advertisedServices ||
            namePrefixes.any { name.startsWith(it, ignoreCase = true) }

    companion object {
        fun parse(data: Map<*, *>): BleProfile {
            fun uuid(key: String): UUID {
                val text = data[key] as? String ?: throw IllegalArgumentException()
                val value = UUID.fromString(text)
                require(value.toString() == text)
                return value
            }
            val prefixes = data["namePrefixes"] as? List<*> ?: throw IllegalArgumentException()
            require(prefixes.size <= 8)
            val names = prefixes.map {
                val name = it as? String ?: throw IllegalArgumentException()
                require(name.isNotBlank() && name.trim() == name && name.length <= 64 && name.none(Char::isISOControl))
                name
            }
            return BleProfile(uuid("serviceUuid"), uuid("writeUuid"), uuid("notifyUuid"), names)
        }
    }
}
