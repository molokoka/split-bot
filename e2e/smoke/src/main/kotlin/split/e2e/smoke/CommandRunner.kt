package split.e2e.smoke

import java.io.File

data class CommandResult(
    val exitCode: Int,
    val stdout: String,
    val stderr: String,
) {
    val succeeded: Boolean get() = exitCode == 0
}

interface CommandRunner {
    fun run(
        command: List<String>,
        workingDir: File? = null,
    ): CommandResult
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
