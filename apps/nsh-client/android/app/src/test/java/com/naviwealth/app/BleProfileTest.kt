package com.naviwealth.app

import org.junit.Assert.*
import org.junit.Test

class BleProfileTest {
    private val profile = mapOf(
        "serviceUuid" to "00001234-0000-1000-8000-00805f9b34fb",
        "writeUuid" to "00001235-0000-1000-8000-00805f9b34fb",
        "notifyUuid" to "00001236-0000-1000-8000-00805f9b34fb",
        "namePrefixes" to listOf("Device-A"),
    )

    @Test fun discoversOnlyReviewedServiceOrNamePrefix() {
        val parsed = BleProfile.parse(profile)
        assertTrue(parsed.matches("unnamed", listOf(profile["serviceUuid"] as String)))
        assertTrue(parsed.matches("device-a-123", emptyList()))
        assertFalse(parsed.matches("another-device", listOf(profile["writeUuid"] as String)))
    }

    @Test fun rejectsUnboundedAndNonCanonicalProfiles() {
        for (input in listOf(
            profile + ("serviceUuid" to "1-2-3-4-5"),
            profile + ("notifyUuid" to "00001236-0000-1000-8000-00805F9B34FB"),
            profile + ("namePrefixes" to listOf("")),
            profile + ("namePrefixes" to List(9) { "Device-$it" }),
        )) {
            assertThrows(IllegalArgumentException::class.java) { BleProfile.parse(input) }
        }
    }
}
