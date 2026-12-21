package split.e2e.smoke

import java.io.File

// The one run's wiring, built on first use so unit tests never touch it.
object SmokeRun {
    private val repoRoot by lazy {
        File(System.getProperty("split.e2e.repoRoot") ?: error("split.e2e.repoRoot is not set"))
    }

    val compose: ComposeRun by lazy { ComposeRun(ComposeStack(ProcessCommandRunner(), repoRoot)) }

    val environment: SmokeEnvironment get() = compose.environment
}
