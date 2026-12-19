package split.e2e.smoke

class KindRun(
    private val cluster: Cluster,
    private val namespace: RunNamespace,
) : SmokeTarget {
    override val environment: SmokeEnvironment get() = namespace

    override suspend fun <T> around(specs: suspend () -> T): T {
        cluster.setUp()
        try {
            namespace.start()
        } catch (
            @Suppress("TooGenericExceptionCaught") e: Exception,
        ) {
            runCatching { cluster.deleteIfCreatedByThisRun() }.exceptionOrNull()?.let(e::addSuppressed)
            throw e
        }
        try {
            return specs()
        } finally {
            try {
                namespace.delete()
            } finally {
                cluster.deleteIfCreatedByThisRun()
            }
        }
    }
}
