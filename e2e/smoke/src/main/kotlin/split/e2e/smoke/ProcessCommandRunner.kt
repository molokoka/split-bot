package split.e2e.smoke

import java.io.File
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import kotlin.time.Duration

private const val TIMED_OUT = -1

class ProcessCommandRunner(
    private val timeout: Duration = Deadlines.COMMAND,
) : CommandRunner {
    override fun run(
        command: List<String>,
        workingDir: File?,
    ): CommandResult {
        val process = ProcessBuilder(command).directory(workingDir).start()
        process.outputStream.close()
        val stderr = CompletableFuture.supplyAsync { process.errorStream.bufferedReader().readText() }
        val stdout = CompletableFuture.supplyAsync { process.inputStream.bufferedReader().readText() }
        if (!process.waitFor(timeout.inWholeMilliseconds, TimeUnit.MILLISECONDS)) {
            process.destroyForcibly()
            return CommandResult(TIMED_OUT, "", "${command.first()} timed out after $timeout")
        }
        return CommandResult(process.exitValue(), stdout.get(), stderr.get())
    }
}
