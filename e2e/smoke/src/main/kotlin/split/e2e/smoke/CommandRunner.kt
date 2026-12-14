package split.e2e.smoke

import java.io.File
import kotlin.time.Duration

data class CommandResult(
    val exitCode: Int,
    val stdout: String,
    val stderr: String,
) {
    val succeeded: Boolean get() = exitCode == 0
}

interface RunningProcess {
    val isAlive: Boolean

    // Null once the output has ended, or when no line arrives within the timeout.
    fun nextOutputLine(timeout: Duration): String?

    fun stop()
}

interface CommandRunner {
    fun run(
        command: List<String>,
        workingDir: File? = null,
    ): CommandResult

    fun start(command: List<String>): RunningProcess
}

class CommandFailed(
    command: List<String>,
    result: CommandResult,
) : IllegalStateException(
        "`${command.joinToString(" ")}` failed with exit code ${result.exitCode}:\n" +
            result.stderr.ifBlank { result.stdout },
    )

fun CommandRunner.runOrFail(
    command: List<String>,
    workingDir: File? = null,
): CommandResult = run(command, workingDir).also { if (!it.succeeded) throw CommandFailed(command, it) }
