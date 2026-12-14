package io.kotest.provided

import io.kotest.core.config.AbstractProjectConfig
import split.e2e.smoke.SmokeRun

// Kotest finds project config at this name, so it also applies when a single spec runs from the IDE.
class ProjectConfig : AbstractProjectConfig() {
    private var namespaceStarted = false

    override suspend fun beforeProject() {
        SmokeRun.cluster.setUp()
        try {
            SmokeRun.namespace.start()
            namespaceStarted = true
        } catch (
            @Suppress("TooGenericExceptionCaught") e: Exception,
        ) {
            runCatching { SmokeRun.cluster.deleteIfCreatedByThisRun() }.exceptionOrNull()?.let(e::addSuppressed)
            throw e
        }
    }

    override suspend fun afterProject() {
        try {
            if (namespaceStarted) SmokeRun.namespace.delete()
        } finally {
            SmokeRun.cluster.deleteIfCreatedByThisRun()
        }
    }
}
