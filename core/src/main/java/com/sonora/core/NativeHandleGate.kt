package com.sonora.core

import java.util.concurrent.locks.ReentrantReadWriteLock
import kotlin.concurrent.read
import kotlin.concurrent.write

/** Prevents disposal while native calls are using the handle. */
internal class NativeHandleGate {
    private val lock = ReentrantReadWriteLock()
    private var handle = 0L

    fun open(create: () -> Long): Long = lock.write {
        if (handle == 0L) handle = create()
        handle
    }

    fun <T> use(block: (Long) -> T): T? = lock.read {
        if (handle == 0L) null else block(handle)
    }

    fun close(dispose: (Long) -> Unit) = lock.write {
        val previous = handle
        handle = 0L
        if (previous != 0L) dispose(previous)
    }
}
