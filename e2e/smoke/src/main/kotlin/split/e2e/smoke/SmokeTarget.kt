package split.e2e.smoke

// A runtime the smoke specs run on: it brings the environment up around the whole run.
interface SmokeTarget {
    val environment: SmokeEnvironment

    suspend fun <T> around(specs: suspend () -> T): T
}
