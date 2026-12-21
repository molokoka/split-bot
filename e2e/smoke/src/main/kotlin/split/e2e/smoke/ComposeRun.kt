package split.e2e.smoke

class ComposeRun(
    private val stack: ComposeStack,
) {
    val environment: SmokeEnvironment get() = stack

    suspend fun <T> around(specs: suspend () -> T): T {
        stack.up()
        try {
            return specs()
        } finally {
            stack.down()
        }
    }
}
