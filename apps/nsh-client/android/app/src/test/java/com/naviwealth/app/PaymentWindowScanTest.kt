package com.naviwealth.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PaymentWindowScanTest {
    private data class Node(
        val text: String? = null,
        val description: String? = null,
        val children: List<Node?> = emptyList(),
        val sensitive: Boolean = false,
    )

    private class Scan {
        var childReads = 0
        var released = 0

        fun collect(root: Node): PaymentWindowScan.Result = PaymentWindowScan.collect(
            root,
            text = { it.text },
            description = { it.description },
            childCount = { it.children.size },
            childAt = { node, i -> childReads++; node.children[i] },
            release = { released++ },
            isSensitive = { it.sensitive },
        )
    }

    @Test
    fun preservesDepthFirstTextOrderAndSkipsRepeatedDescriptions() {
        val scan = Scan()
        val result = scan.collect(Node(" 账单详情 ", "账单详情", listOf(
            Node("当前状态", children = listOf(Node("支付成功"))),
            Node("交易单号", "420123"),
        )))
        assertTrue(result.complete)
        assertEquals(listOf("账单详情", "当前状态", "支付成功", "交易单号", "420123"), result.texts)
        assertEquals(3, scan.childReads)
        assertEquals(4, scan.released)
        assertEquals(4, result.visited)
        assertNull(result.limitReason)
    }

    @Test
    fun boundsActualVisitsEvenWithoutTextOrAvailableChildren() {
        val scan = Scan()
        val result = scan.collect(Node(children = List(1000) { null }))
        assertFalse(result.complete)
        assertEquals(319, scan.childReads)
        assertEquals(1, scan.released)
        assertEquals(320, result.visited)
        assertTrue(result.texts.isEmpty())
        assertEquals("nodes", result.limitReason)
        val emptyNodes = Scan()
        assertFalse(emptyNodes.collect(Node(children = List(1000) { Node() })).complete)
        assertEquals(319, emptyNodes.childReads)
        assertEquals(320, emptyNodes.released)
    }

    @Test
    fun exactLimitsAreCompleteButAnUnreadChildIsNot() {
        val scan = Scan()
        assertTrue(scan.collect(Node(children = List(319) { Node("文本") })).complete)
        assertEquals(319, scan.childReads)
        var nested = Node("最深")
        repeat(65) { nested = Node(children = listOf(nested)) }
        val deep = Scan()
        val deepResult = deep.collect(nested)
        assertFalse(deepResult.complete)
        assertEquals("depth", deepResult.limitReason)
        assertEquals(64, deep.childReads)
        assertEquals(65, deep.released)
        val textResult = Scan().collect(Node(children = List(161) { Node("文本", "描述") }))
        assertFalse(textResult.complete)
        assertEquals("texts", textResult.limitReason)
        assertEquals(320, textResult.texts.size)
        assertEquals(161, textResult.visited)
    }

    @Test
    fun sensitiveNodeStopsTheScanWithoutReadingItsText() {
        val scan = Scan()
        val result = scan.collect(Node(children = listOf(Node("支付成功"), Node(sensitive = true), Node("¥20"))))
        assertFalse(result.complete)
        assertTrue(result.sensitive)
        assertNull(result.limitReason)
        assertEquals(listOf("支付成功"), result.texts)
        assertEquals(2, scan.childReads)
        assertEquals(3, scan.released)
        assertEquals(3, result.visited)
    }
}

class RecentPaymentScreenTest {
    private val window = RecentPaymentScreen.Window(PaymentScreenExtractor.PACKAGE_WECHAT, 1, 1L, 1L)
    private val texts = listOf("支付成功", "饭店", "¥20")

    @Test
    fun memoExpiresWithoutSlidingAndOnlyCoversIdenticalSnapshots() {
        val memo = RecentPaymentScreen()
        var parses = 0
        fun inspect(input: List<String>, now: Long) = memo.inspect(window, input, now) { parses++; "captured" }
        assertEquals(RecentPaymentScreen.Inspection("captured", false), inspect(texts, 1000))
        assertEquals(RecentPaymentScreen.Inspection("duplicate", true), inspect(texts, 2000))
        assertEquals(RecentPaymentScreen.Inspection("duplicate", true), inspect(texts, 3999))
        assertEquals(1, parses)
        assertEquals(RecentPaymentScreen.Inspection("captured", false), inspect(texts, 4000))
        assertEquals(RecentPaymentScreen.Inspection("captured", false), inspect(listOf("支付成功", "饭店", "¥21"), 4500))
        assertEquals(3, parses)
    }

    @Test
    fun changesInSessionWindowOrNodeBoundariesAreNotSuppressed() {
        val memo = RecentPaymentScreen()
        var parses = 0
        fun inspect(key: RecentPaymentScreen.Window, input: List<String>): String? =
            memo.inspect(key, input, 1000) { parses++; "no_status" }.reason
        assertEquals("no_status", inspect(window, listOf("ab", "c")))
        assertEquals("no_status", inspect(window, listOf("ab", "c")))
        assertEquals(1, parses)
        inspect(window, listOf("a", "bc"))
        inspect(window.copy(windowId = 2), listOf("a", "bc"))
        inspect(window.copy(stateGeneration = 2, windowId = 2), listOf("a", "bc"))
        inspect(window.copy(captureGeneration = 2, stateGeneration = 2, windowId = 2), listOf("a", "bc"))
        inspect(window.copy(packageName = PaymentScreenExtractor.PACKAGE_ALIPAY, captureGeneration = 2, stateGeneration = 2, windowId = 2), listOf("a", "bc"))
        assertEquals(6, parses)
    }

    @Test
    fun cancelledParseDoesNotSuppressRetry() {
        val memo = RecentPaymentScreen()
        assertEquals(RecentPaymentScreen.Inspection(null, false), memo.inspect(window, texts, 1000) { null })
        assertEquals(RecentPaymentScreen.Inspection("captured", false), memo.inspect(window, texts, 1500) { "captured" })
    }
}
