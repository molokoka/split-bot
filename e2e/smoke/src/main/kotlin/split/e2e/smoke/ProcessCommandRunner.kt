package split.e2e.smoke

import java.io.File
import java.util.Optional
import java.util.concurrent.CompletableFuture
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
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
            // A child that outlives the kill keeps the pipes open, so take only what was already read.
            val partial = stderr.getNow("")
            return CommandResult(TIMED_OUT, stdout.getNow(""), "$partial\n${command.first()} timed out after $timeout")
        }
        return CommandResult(process.exitValue(), stdout.get(), stderr.get())
    }

    override fun start(command: List<String>): RunningProcess {
        val process = ProcessBuilder(command).redirectError(ProcessBuilder.Redirect.INHERIT).start()
        val lines = LinkedBlockingQueue<Optional<String>>()
        // Drained all the time: kubectl port-forward logs every connection, and a full pipe would stall it.
        thread(isDaemon = true, name = "output of ${command.first()}") {
            process.inputStream.bufferedReader().useLines { output -> output.forEach { lines.put(Optional.of(it)) } }
            lines.put(Optional.empty())
        }
        return object : RunningProcess {
            private var ended = false

            override val isAlive: Boolean get() = process.isAlive

            override fun nextOutputLine(timeout: Duration): String? {
                val next = if (ended) null else lines.poll(timeout.inWholeMilliseconds, TimeUnit.MILLISECONDS)
                if (next?.isEmpty == true) ended = true
                return next?.orElse(null)
            }

            override fun stop() {
                process.destroy()
                process.waitFor()
            }
        }
    }
}
