package com.naviwealth.app

import java.security.MessageDigest

/** Limits actual window reads, including unavailable child slots, not just text. */
internal object PaymentWindowScan {
    private const val MAX_TREE_NODES = 320
    private const val MAX_TREE_DEPTH = 64
    private const val MAX_TEXTS = 320

    data class Result(val texts: List<String>, val complete: Boolean, val sensitive: Boolean, val visited: Int,
        val limitReason: String?)

    fun <Node> collect(
        root: Node,
        text: (Node) -> CharSequence?,
        description: (Node) -> CharSequence?,
        childCount: (Node) -> Int,
        childAt: (Node, Int) -> Node?,
        release: (Node) -> Unit,
        isSensitive: (Node) -> Boolean = { false },
    ): Result {
        val texts = ArrayList<String>(64)
        var visited = 1
        var complete = true
        var sensitive = false
        var limitReason: String? = null

        fun visit(node: Node, depth: Int) {
            try {
                if (isSensitive(node)) {
                    sensitive = true
                    complete = false
                    return
                }
                val label = text(node)?.toString()?.trim()
                if (!label.isNullOrEmpty()) texts.add(label)
                val desc = description(node)?.toString()?.trim()
                if (!desc.isNullOrEmpty() && desc.length <= 120 && desc != label) {
                    if (texts.size == MAX_TEXTS) {
                        complete = false
                        limitReason = "texts"
                        return
                    }
                    texts.add(desc)
                }
                val children = childCount(node)
                for (i in 0 until children) {
                    limitReason = when {
                        depth == MAX_TREE_DEPTH -> "depth"
                        visited == MAX_TREE_NODES -> "nodes"
                        texts.size == MAX_TEXTS -> "texts"
                        else -> null
                    }
                    if (limitReason != null) {
                        complete = false
                        break
                    }
                    visited++
                    childAt(node, i)?.let { visit(it, depth + 1) }
                    if (!complete) break
                }
            } finally {
                release(node)
            }
        }

        visit(root, 0)
        return Result(texts, complete, sensitive, visited, limitReason)
    }
}

/** A short, non-sliding memo of one parsed snapshot; never retains raw screen text. */
internal class RecentPaymentScreen {
    private companion object {
        const val TTL_MS = 3000L
    }

    data class Window(
        val packageName: String,
        val windowId: Int,
        val stateGeneration: Long,
        val captureGeneration: Long,
    )

    private data class Entry(
        val window: Window,
        val fingerprint: ByteArray,
        val at: Long,
        val reason: String,
    )

    private var last: Entry? = null

    data class Inspection(val reason: String?, val cacheHit: Boolean)

    fun inspect(window: Window, texts: List<String>, now: Long, parse: () -> String?): Inspection {
        val digest = MessageDigest.getInstance("SHA-256")
        for (text in texts) {
            val bytes = text.toByteArray(Charsets.UTF_8)
            // Length prefixes prevent distinct node boundaries sharing the same digest input.
            for (shift in 24 downTo 0 step 8) digest.update((bytes.size ushr shift).toByte())
            digest.update(bytes)
        }
        val fingerprint = digest.digest()
        val previous = last
        if (previous != null && previous.window == window &&
            now - previous.at in 0 until TTL_MS && previous.fingerprint.contentEquals(fingerprint)
        ) {
            return Inspection(if (previous.reason == "captured") "duplicate" else previous.reason, true)
        }
        val reason = parse() ?: return Inspection(null, false)
        last = Entry(window, fingerprint, now, reason)
        return Inspection(reason, false)
    }
}
