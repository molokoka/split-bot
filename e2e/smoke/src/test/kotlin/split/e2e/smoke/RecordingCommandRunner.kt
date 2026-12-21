package split.e2e.smoke

import java.io.File

class RecordingCommandRunner(
    private val respond: (List<String>) -> CommandResult = { ok() },
) : CommandRunner {
    val commands = mutableListOf<List<String>>()

    override fun run(
        command: List<String>,
        workingDir: File?,
    ): CommandResult {
        commands += command
        return respond(command)
    }

    fun commandLines(): List<String> = commands.map { it.joinToString(" ") }
}

fun ok(stdout: String = ""): CommandResult = CommandResult(0, stdout, "")

fun failed(stderr: String = "error"): CommandResult = CommandResult(1, "", stderr)
