package split.e2e.smoke

class ComposeRun(
    private val stack: ComposeStack,
) : SmokeTarget {
    override val environment: SmokeEnvironment get() = stack

    override suspend fun <T> around(specs: suspend () -> T): T {
        stack.up()
        try {
            return specs()
        } finally {
            stack.down()
        }
    }
}
